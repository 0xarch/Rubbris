#!/usr/bin/env python3
"""Check gettext catalogs and Rubbris named placeholders without launching GTK."""
import ast
import re
import subprocess
import tempfile
from pathlib import Path
from update import ROOT, extract


def entries(path):
  records = []
  record = {}
  field = None
  for line in path.read_text().splitlines() + ['']:
    if not line.strip():
      if record:
        records.append(record)
      record = {}
      field = None
    elif line.startswith('#'):
      continue
    elif line.startswith('"') and field:
      record[field] += ast.literal_eval(line)
    else:
      match = re.match(r'(msgid|msgstr) (".*")$', line)
      if match:
        field = match[1]
        record[field] = ast.literal_eval(match[2])
  return {record['msgid']: record.get('msgstr', '') for record in records if record.get('msgid')}


def main():
  expected = set(extract())
  if any(re.search(r'[\u3400-\u9fff]', message) for message in expected):
    raise SystemExit('Source message IDs must use English; put translations in language PO files')
  template = set(entries(ROOT / 'po/rubbris.pot'))
  if expected != template:
    raise SystemExit('Message template is stale; run scripts/i18n/update.py')
  placeholders = lambda value: set(re.findall(r'\{[A-Za-z_][A-Za-z_0-9]*\}', value))
  with tempfile.TemporaryDirectory(prefix='rubbris-catalog-check-') as temporary:
    for language in ['zh_CN']:
      path = ROOT / f'po/{language}.po'
      values = entries(path)
      if set(values) != expected:
        raise SystemExit(f'{path}: missing or obsolete messages')
      for message, translated in values.items():
        if not translated:
          raise SystemExit(f'{path}: untranslated message: {message}')
        if placeholders(message) != placeholders(translated):
          raise SystemExit(f'{path}: placeholder mismatch: {message}')
      subprocess.run(['msgfmt', '--check', '--check-format', '-o', str(Path(temporary) / f'{language}.mo'), str(path)], check=True)
      print(f'{language}: {len(values)} messages checked')


if __name__ == '__main__':
  main()
