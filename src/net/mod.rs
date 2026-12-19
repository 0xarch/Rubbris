use std::{fs::File, io::Write, path::Path, time::{Duration, Instant}};
use reqwest::{Client, Url};
use sha2::{Digest, Sha256, Sha512};
use crate::context::TaskContext;

fn client(url: &str) -> Result<Client, String>
{
  let url = Url::parse(url).map_err(|e| e.to_string())?;
  let loopback = matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
  if url.scheme() != "https" && !(url.scheme() == "http" && loopback)
  { return Err(crate::tr!("Download URL must use HTTPS (HTTP is allowed for loopback tests)")); }
  Client::builder().user_agent(concat!("Rubbris/", env!("CARGO_PKG_VERSION")))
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
  let data = fetch(url, 8 * 1024 * 1024, || crate::tr!("Component catalog exceeds 8 MiB"), context)?;
  serde_json::from_slice(&data).map_err(|e| e.to_string())
}

pub fn sha512sum(url: &str, context: &TaskContext) -> Result<String, String>
{
  let data = fetch(url, 4096, || crate::tr!("Invalid SHA-512 checksum"), context)?;
  std::str::from_utf8(&data).ok().and_then(|text| text.split_whitespace().next())
    .filter(|hash| hash.len() == 128 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
    .map(str::to_owned).ok_or_else(|| crate::tr!("Invalid SHA-512 checksum"))
}

fn fetch(url: &str, limit: usize, oversized: impl Fn() -> String, context: &TaskContext) -> Result<Vec<u8>, String>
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
        if data.len() + chunk.len() > limit
        { return Err(oversized()); }
        data.extend_from_slice(&chunk);
      }
      Ok(data)
    };
    tokio::select!
    {
      result = operation => result,
      _ = cancelled(context) => Err(crate::tr!("Task cancelled")),
    }
  })
}

async fn cancelled(context: &TaskContext)
{
  while !context.is_cancelled() { tokio::time::sleep(Duration::from_millis(100)).await; }
}

pub fn download(url: &str, target: &Path, expected: Option<&str>, context: &TaskContext) -> Result<String, String>
{
  download_checked(url, target, expected, None, context)
}

pub fn download_checked(url: &str, target: &Path, expected: Option<&str>, sha512: Option<&str>, context: &TaskContext) -> Result<String, String>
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
      let mut extra = sha512.map(|_| Sha512::new());
      let mut current = 0;
      let mut last = Instant::now();
      while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())?
      {
        context.check()?;
        current += chunk.len() as u64;
        if current > 8 * 1024 * 1024 * 1024 { return Err(crate::tr!("Download exceeds the 8 GiB limit")); }
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        hash.update(&chunk);
        if let Some(extra) = &mut extra { extra.update(&chunk); }
        if last.elapsed() >= Duration::from_millis(100)
        {
          context.progress(&crate::tr!("Downloading component"), current, total);
          last = Instant::now();
        }
      }
      if total.is_some_and(|size| size != current) { return Err(crate::tr!("Download size mismatch")); }
      file.sync_all().map_err(|e| e.to_string())?;
      let digest = format!("{:x}", hash.finalize());
      if expected.is_some_and(|value| !value.eq_ignore_ascii_case(&digest)) { return Err(crate::tr!("SHA-256 verification failed; the component was not installed")); }
      if let (Some(extra), Some(checksum)) = (extra, sha512)
        && !checksum.eq_ignore_ascii_case(&format!("{:x}", extra.finalize()))
      { return Err(crate::tr!("SHA-512 verification failed. The component was not installed.")); }
      context.progress(&crate::tr!("Download complete"), current, total);
      context.log(crate::tr!("SHA-256: {digest}\n", digest = digest));
      Ok(digest)
    };
    tokio::select!
    {
      result = operation => result,
      _ = cancelled(context) => Err(crate::tr!("Task cancelled")),
    }
  })
}
