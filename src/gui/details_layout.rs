pub fn banner_position(height: f64, offset: f64) -> (f64, i32)
{
  let height = height.max(1.0);
  let offset = offset.max(0.0);
  ((1.0 - offset / height).clamp(0.0, 1.0), (height - offset).max(0.0).round() as i32)
}

pub fn format_playtime(seconds: u64) -> String
{
  if seconds < 60 { crate::tr!("{seconds} seconds", seconds = seconds) }
  else if seconds < 3600 { crate::tr!("{minutes} minutes", minutes = seconds / 60) }
  else { crate::tr!("{hours} hours {minutes} minutes", hours = seconds / 3600, minutes = seconds % 3600 / 60) }
}
