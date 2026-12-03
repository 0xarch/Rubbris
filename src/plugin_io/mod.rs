use std::{io::{BufReader, Read}, os::unix::process::CommandExt, path::Path, process::{Child, Command, Stdio}, sync::mpsc::{self, Receiver, SyncSender}, thread, time::{Duration, Instant}};
use serde_json::{json, Value};
use crate::{context::TaskContext, plugin_api::{read_frame, write_frame}};

pub struct Connection
{
  child: Child,
  outgoing: SyncSender<Value>,
  incoming: Receiver<Result<Value, String>>,
  next_id: u64,
}

impl Connection
{
  pub fn start(program: &Path, context: &TaskContext) -> Result<Self, String>
  {
    let mut child = Command::new(program).process_group(0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let mut input = child.stdin.take().expect("piped stdin");
    let mut output = BufReader::new(child.stdout.take().expect("piped stdout"));
    let mut errors = child.stderr.take().expect("piped stderr");
    let (outgoing, writes) = mpsc::sync_channel(8);
    let (sender, incoming) = mpsc::sync_channel(32);
    let failed = sender.clone();
    thread::spawn(move || {
      while let Ok(value) = writes.recv()
      { if let Err(error) = write_frame(&mut input, &value) { let _ = failed.send(Err(error)); break; } }
    });
    thread::spawn(move || {
      loop {
        match read_frame(&mut output) {
          Ok(Some(value)) => if sender.send(Ok(value)).is_err() { break; },
          Ok(None) => { let _ = sender.send(Err(crate::tr!("Plugin connection closed"))); break; }
          Err(error) => { let _ = sender.send(Err(error)); break; }
        }
      }
    });
    let context = context.clone();
    thread::spawn(move || { let mut bytes = [0; 4096]; while let Ok(count) = errors.read(&mut bytes) { if count == 0 { break; } context.log(String::from_utf8_lossy(&bytes[..count]).into_owned()); } });
    Ok(Self { child, outgoing, incoming, next_id: 0 })
  }

  pub fn call(&mut self, method: &str, params: Value, context: &TaskContext, timeout: Duration, mut callback: impl FnMut(&str, Value) -> Result<Value, String>) -> Result<Value, String>
  {
    self.next_id += 1; let id = self.next_id;
    self.outgoing.try_send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})).map_err(|e| e.to_string())?;
    let deadline = Instant::now() + timeout;
    loop
    {
      if context.is_cancelled()
      {
        let _ = self.outgoing.try_send(json!({"jsonrpc":"2.0","method":"tasks.cancel","params":{"task_id":id}}));
        // Give cooperative providers a short cleanup window, then Drop kills
        // the control group. Games use a different group and supervisor.
        let until=Instant::now()+Duration::from_millis(300);
        while Instant::now()<until {
          if let Ok(Ok(value))=self.incoming.recv_timeout(Duration::from_millis(20))
            && value.get("id").and_then(Value::as_u64)==Some(id) {break;}
        }
        return Err(crate::tr!("Task cancelled"));
      }
      if Instant::now() >= deadline { return Err(crate::tr!("Plugin request timed out")); }
      match self.incoming.recv_timeout(Duration::from_millis(50))
      {
        Ok(Ok(value)) => {
          if let Some(method) = value.get("method").and_then(Value::as_str)
          {
            if let Some(callback_id) = value.get("id")
            {
              let result = callback(method, value.get("params").cloned().unwrap_or(Value::Null));
              let response = match result {
                Ok(result) => json!({"jsonrpc":"2.0","id":callback_id,"result":result}),
                Err(error) => json!({"jsonrpc":"2.0","id":callback_id,"error":{"code":-32000,"message":error}}),
              };
              self.outgoing.try_send(response).map_err(|e| e.to_string())?;
            }
            else if value["params"]["task_id"].as_u64() == Some(id)
            {
              if method == "tasks.log" && let Some(message) = value["params"]["message"].as_str() { context.log(message.into()); }
              if method == "tasks.progress" { context.progress(value["params"]["label"].as_str().unwrap_or(""), value["params"]["current"].as_u64().unwrap_or(0), value["params"]["total"].as_u64()); }
            }
          }
          else if value.get("id").and_then(Value::as_u64) == Some(id)
          {
            if let Some(error) = value.get("error") { return Err(error["message"].as_str().unwrap_or("Plugin error").into()); }
            return value.get("result").cloned().ok_or_else(|| "Missing RPC result".into());
          }
          else { return Err(crate::tr!("Unexpected RPC response ID")); }
        }
        Ok(Err(error)) => return Err(error),
        Err(mpsc::RecvTimeoutError::Timeout) => {},
        Err(error) => return Err(error.to_string()),
      }
    }
  }
}

impl Drop for Connection
{
  fn drop(&mut self)
  {
    // Control processes never share the independently supervised game group.
    unsafe { libc::kill(-(self.child.id() as i32), libc::SIGKILL); }
    let _ = self.child.wait();
  }
}
