#[derive(Default)]
pub struct LibraryFilter
{
  pub query: String,
  pub runner: Option<String>,
  pub favorite: bool,
  pub category: Option<String>,
}

impl LibraryFilter
{
  pub fn matches(&self, name: &str, runner: &str, favorite: bool, categories: &[String]) -> bool
  {
    if self.favorite && !favorite { return false; }
    if self.category.as_ref().is_some_and(|name| !categories.iter().any(|category| category.to_lowercase() == name.to_lowercase())) { return false; }
    if self.runner.as_ref().is_some_and(|selected| selected != runner) { return false; }
    if self.query.trim().is_empty() {return true;}
    let kind = match runner { "linux" => crate::tr!("Native application linux"), "wine" => "wine".into(), other => crate::plugin::type_name(other) };
    let text = format!("{name} {kind}").to_lowercase();
    self.query.to_lowercase().split_whitespace().all(|word| text.contains(word))
  }
}
