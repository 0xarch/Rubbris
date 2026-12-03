//! Declarative resource catalogs shared by the host and official plugins.
//! Network access and installation stay in the host's cancellable task layer.
use std::collections::BTreeSet;
use serde_json::Value;
use crate::{plugin_api::Resource,types::ComponentRelease,tr};

pub fn metadata_url(resource:&Resource)->Option<String>
{
  match resource.source.as_str() {
    "lutris"=>Some(format!("https://lutris.net/api/runners/{}",resource.runner)),
    "github"=>Some(format!("https://api.github.com/repos/{}/releases?per_page=10",resource.repository)),
    _=>None,
  }
}

fn component(resource:&Resource,version:&str,url:&str,sha256:Option<String>)->Option<ComponentRelease>
{
  if version.is_empty() || !url.starts_with("https://") {return None;}
  Some(ComponentRelease {name:resource.id.clone(),version:version.into(),url:url.into(),sha256,kind:resource.id.clone()})
}

fn supported_asset(name:&str)->bool
{
  let lower=name.to_ascii_lowercase();
  [".tar.gz",".tar.xz",".tar.zst",".tar.bz2",".tgz",".tar",".zip",".7z",".appimage",".exe"].iter().any(|suffix|lower.ends_with(suffix))
}

/// Parse source metadata without filesystem or network side effects.
/// Filters apply to asset names for GitHub, and versions for Lutris catalogs.
pub fn releases(resource:&Resource,metadata:&Value)->Result<Vec<ComponentRelease>,String>
{
  let mut result=vec![];
  if !resource.architectures.is_empty() && !resource.architectures.iter().any(|arch|arch==std::env::consts::ARCH) {return Ok(result);}
  match resource.source.as_str() {
    "manual"=>return Ok(result),
    "direct"=> {
      let version=if resource.version=="nightly" {
        // Buildbot nightly URLs are mutable; use a daily cache identity.
        let days=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_secs()/86400;
        format!("nightly-{days}")
      } else {resource.version.clone()};
      if let Some(release)=component(resource,&version,&resource.url,None) {result.push(release);}
    },
    "lutris"=> {
      let versions=metadata["versions"].as_array().ok_or_else(||tr!("Invalid Lutris runner catalog"))?;
      // Prefer the upstream default, then the remaining versions newest first.
      let mut versions=versions.iter().rev().collect::<Vec<_>>();
      versions.sort_by_key(|version|version["default"].as_bool()!=Some(true));
      for item in versions {
        let arch=item["architecture"].as_str().unwrap_or("");
        if arch!=std::env::consts::ARCH && arch!="all" {continue;}
        let version=item["version"].as_str().unwrap_or("");
        if resource.id=="retroarch" && !version.starts_with("retroarch-") {continue;}
        if !resource.asset_filters.iter().all(|token|version.to_ascii_lowercase().contains(&token.to_ascii_lowercase())) {continue;}
        if let Some(release)=component(resource,version,item["url"].as_str().unwrap_or(""),item["sha256"].as_str().map(str::to_owned)) {result.push(release);}
      }
    },
    "github"=> {
      let versions=metadata.as_array().ok_or_else(||tr!("Invalid GitHub release catalog format"))?;
      for item in versions {
        // Some official emulators publish their only builds as continuous prereleases.
        if item["draft"].as_bool()==Some(true) {continue;}
        let Some(assets)=item["assets"].as_array() else {continue;};
        for asset in assets {
          let name=asset["name"].as_str().unwrap_or("");let lower=name.to_ascii_lowercase();
          if !supported_asset(name) || !resource.asset_filters.iter().all(|token|lower.contains(&token.to_ascii_lowercase())) {continue;}
          let tag=item["tag_name"].as_str().unwrap_or("");
          // Continuous tags are mutable: publication timestamps distinguish actual builds.
          let version=if matches!(tag,"continuous"|"latest"|"nightly") {
            format!("{}-{}",tag,asset["updated_at"].as_str().or_else(||item["published_at"].as_str()).unwrap_or("unknown").replace([':', '/'],"-"))
          } else {tag.to_owned()};
          let sha256=asset["digest"].as_str().and_then(|digest|digest.strip_prefix("sha256:")).map(str::to_owned);
          if let Some(release)=component(resource,&version,asset["browser_download_url"].as_str().unwrap_or(""),sha256) {result.push(release);}
        }
      }
    },
    _=>return Err(tr!("Unknown plugin resource source")),
  }
  let mut seen=BTreeSet::new();
  result.retain(|release|seen.insert((release.version.clone(),release.url.clone())));
  Ok(result)
}
