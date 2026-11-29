#[derive(Default)]
pub struct LibraryFilter
{
  pub query: String,
  pub runner: Option<String>,
}

impl LibraryFilter
{
  pub fn matches(&self, name: &str, runner: &str) -> bool
  {
    if self.runner.as_ref().is_some_and(|selected| selected != runner) { return false; }
    let kind = match runner { "linux" => "原生程序 linux", "wine" => "wine", other => other };
    let text = format!("{name} {kind}").to_lowercase();
    self.query.to_lowercase().split_whitespace().all(|word| text.contains(word))
  }
}
