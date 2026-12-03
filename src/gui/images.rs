//! Decode local artwork on Gio's worker pool; widgets only receive pixel data.
use std::{cell::RefCell,collections::{HashMap,VecDeque},time::{Duration,Instant}};
use gtk::{gdk,glib,prelude::*};
type Key=(String,i32);
type Callback=Box<dyn FnOnce(Option<gdk::Texture>)>;
#[derive(Default)]
struct Cache
{
  entries:VecDeque<(Key,Option<gdk::Texture>,Instant,usize)>,
  pending:HashMap<Key,Vec<Callback>>,
  bytes:usize,
}
thread_local! {static CACHE:RefCell<Cache>=RefCell::new(Cache::default());}

pub fn invalidate()
{
  CACHE.with(|cache| {let mut cache=cache.borrow_mut();cache.entries.clear();cache.bytes=0;});
}

pub fn load(path:String,size:i32,callback:impl FnOnce(Option<gdk::Texture>)+'static)
{
  if path.is_empty() {callback(None);return;}
  let key=(path,size);
  let cached=CACHE.with(|cache| {
    let mut cache=cache.borrow_mut();
    let position=cache.entries.iter().position(|(existing,_,time,_)|existing==&key && time.elapsed()<Duration::from_secs(5));
    position.map(|position| {let entry=cache.entries.remove(position).expect("cached image");let texture=entry.1.clone();cache.entries.push_back(entry);texture})
  });
  if let Some(texture)=cached {callback(texture);return;}
  let start=CACHE.with(|cache| {
    let mut cache=cache.borrow_mut();let start=!cache.pending.contains_key(&key);
    cache.pending.entry(key.clone()).or_default().push(Box::new(callback));start
  });
  if !start {return;}
  glib::spawn_future_local(async move {
    let source=key.clone();
    let pixels=gtk::gio::spawn_blocking(move || {
      let pixbuf=gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&source.0,source.1,source.1,true).ok()?;
      Some((pixbuf.width(),pixbuf.height(),pixbuf.rowstride() as usize,pixbuf.has_alpha(),pixbuf.read_pixel_bytes().as_ref().to_vec()))
    }).await.ok().flatten();
    let bytes=pixels.as_ref().map(|pixels|pixels.4.len()).unwrap_or(0);
    let texture=pixels.map(|(width,height,stride,alpha,pixels)| {
      gdk::MemoryTexture::new(width,height,if alpha {gdk::MemoryFormat::R8g8b8a8} else {gdk::MemoryFormat::R8g8b8},&glib::Bytes::from_owned(pixels),stride).upcast::<gdk::Texture>()
    });
    let callbacks=CACHE.with(|cache| {
      let mut cache=cache.borrow_mut();
      if let Some(position)=cache.entries.iter().position(|(existing,_,_,_)|existing==&key) {let entry=cache.entries.remove(position).expect("cached image");cache.bytes-=entry.3;}
      cache.bytes+=bytes;cache.entries.push_back((key.clone(),texture.clone(),Instant::now(),bytes));
      while cache.entries.len()>64 || cache.bytes>32*1024*1024 {if let Some(entry)=cache.entries.pop_front() {cache.bytes-=entry.3;}}
      cache.pending.remove(&key).unwrap_or_default()
    });
    for callback in callbacks {callback(texture.clone());}
  });
}
