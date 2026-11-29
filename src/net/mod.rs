use std::{fs::File, io::Write, path::Path, time::{Duration, Instant}};
use reqwest::{Client, Url};
use sha2::{Digest, Sha256};
use crate::context::TaskContext;

fn client(url: &str) -> Result<Client, String>
{
  let url = Url::parse(url).map_err(|e| e.to_string())?;
  let loopback = matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
  if url.scheme() != "https" && !(url.scheme() == "http" && loopback)
  { return Err("下载地址须为 HTTPS（本地回环测试可用 HTTP）".into()); }
  Client::builder().user_agent("Rubbris/0.9.0")
    .https_only(!loopback).connect_timeout(Duration::from_secs(15))
    .read_timeout(Duration::from_secs(30)).redirect(reqwest::redirect::Policy::limited(8))
    .build().map_err(|e| e.to_string())
}

fn execute<T>(future: impl std::future::Future<Output = Result<T, String>>) -> Result<T, String>
{
  tokio::runtime::Builder::new_current_thread().enable_all().build()
    .map_err(|e| e.to_string())?.block_on(future)
}

pub fn json(url: &str, context: &TaskContext) -> Result<serde_json::Value, String>
{
  execute(async
  {
    let operation = async
    {
      let response = client(url)?.get(url).send().await.map_err(|e| e.to_string())?
        .error_for_status().map_err(|e| e.to_string())?;
      let mut response = response;
      let mut data = Vec::new();
      while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())?
      {
        if data.len() + chunk.len() > 8 * 1024 * 1024 { return Err("组件目录超过 8 MiB".into()); }
        data.extend_from_slice(&chunk);
      }
      serde_json::from_slice(&data).map_err(|e| e.to_string())
    };
    tokio::select!
    {
      result = operation => result,
      _ = cancelled(context) => Err("任务已取消".into()),
    }
  })
}

async fn cancelled(context: &TaskContext)
{
  while !context.is_cancelled() { tokio::time::sleep(Duration::from_millis(100)).await; }
}

pub fn download(url: &str, target: &Path, expected: Option<&str>, context: &TaskContext) -> Result<String, String>
{
  execute(async
  {
    let operation = async
    {
      context.check()?;
      let mut response = client(url)?.get(url).send().await.map_err(|e| e.to_string())?
        .error_for_status().map_err(|e| e.to_string())?;
      let total = response.content_length();
      let mut file = File::options().write(true).create_new(true).open(target).map_err(|e| e.to_string())?;
      let mut hash = Sha256::new();
      let mut current = 0;
      let mut last = Instant::now();
      while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())?
      {
        context.check()?;
        current += chunk.len() as u64;
        if current > 8 * 1024 * 1024 * 1024 { return Err("下载超过 8 GiB 限制".into()); }
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        hash.update(&chunk);
        if last.elapsed() >= Duration::from_millis(100)
        {
          context.progress("下载组件", current, total);
          last = Instant::now();
        }
      }
      if total.is_some_and(|size| size != current) { return Err("下载长度不符".into()); }
      file.sync_all().map_err(|e| e.to_string())?;
      let digest = format!("{:x}", hash.finalize());
      if expected.is_some_and(|value| !value.eq_ignore_ascii_case(&digest)) { return Err("SHA-256 校验失败，组件未安装".into()); }
      context.progress("下载完成", current, total);
      context.log(format!("SHA-256：{digest}\n"));
      Ok(digest)
    };
    tokio::select!
    {
      result = operation => result,
      _ = cancelled(context) => Err("任务已取消".into()),
    }
  })
}
