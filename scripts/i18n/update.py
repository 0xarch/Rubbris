#!/usr/bin/env python3
"""Refresh gettext catalogs from Rust literals and merge existing translations."""
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PO = ROOT / 'po'
TOKEN = re.compile(r"//[^\n]*|/\*.*?\*/|'(?:\\.|[^'\\\n])'|r(?P<hashes>\#*)\".*?\"(?P=hashes)|\"(?:\\.|[^\"\\])*\"", re.DOTALL)
HEADER = ('Project-Id-Version: Rubbris\nReport-Msgid-Bugs-To: https://github.com/0xarch/Rubbris/issues\n'
     'POT-Creation-Date: 2026-12-01 00:00+0000\nPO-Revision-Date: 2026-12-01 00:00+0000\n'
     'Last-Translator: Rubbris contributors\nLanguage-Team: Rubbris contributors\n'
     'MIME-Version: 1.0\nContent-Type: text/plain; charset=UTF-8\nContent-Transfer-Encoding: 8bit\n')


def quote(value):
  return json.dumps(value, ensure_ascii=False)


def catalog(messages, language='', translations=None):
  header = HEADER
  if language:
    header += f'Language: {language}\n'
    header += 'Plural-Forms: nplurals=1; plural=0;\n' if language == 'zh_CN' else 'Plural-Forms: nplurals=2; plural=(n != 1);\n'
  result = ['# Rubbris translations.\n# SPDX-License-Identifier: GPL-3.0-only\n', 'msgid ""\nmsgstr ' + quote(header) + '\n']
  for message, references in sorted(messages.items()):
    result.append('#: ' + ' '.join(sorted(references)) + '\nmsgid ' + quote(message) + '\nmsgstr ' + quote((translations or {}).get(message, '')) + '\n')
  return '\n'.join(result)


def extract():
  messages = {}
  # tr! translates immediately; mark! marks const labels translated at display time.
  for path in sorted([*(ROOT / 'src').rglob('*.rs'), *(ROOT / 'plugins').rglob('*.rs')]):
    source = path.read_text()
    for match in TOKEN.finditer(source):
      if not match.group().startswith('"'): continue
      try:
        message = json.loads(match.group())
      except json.JSONDecodeError:
        continue
      prefix = source[max(0, match.start() - 32):match.start()]
      if not re.search(r'\b(?:tr|mark)!\(\s*$', prefix):
        continue
      line = source.count('\n', 0, match.start()) + 1
      messages.setdefault(message, set()).add(f'{path.relative_to(ROOT)}:{line}')
  # Official plugin metadata shares the bundled translation domain.
  def labels(value, reference):
    if isinstance(value, dict):
      for key, child in value.items():
        if key in ['title', 'description', 'placeholder', 'name'] and isinstance(child, str) and child:
          messages.setdefault(child, set()).add(reference)
        elif isinstance(child, (list, dict)):
          labels(child, reference)
    elif isinstance(value, list):
      for child in value: labels(child, reference)
  for manifest in (ROOT / 'plugins').glob('*/manifest.json'):
    labels(json.loads(manifest.read_text()), str(manifest.relative_to(ROOT)))
  for message in json.loads((PO / 'extra-messages.json').read_text()):
    messages.setdefault(message, set()).add('po/extra-messages.json')
  return messages


def main():
  PO.mkdir(exist_ok=True)
  messages = extract()
  (PO / 'rubbris.pot').write_text(catalog(messages))
  for language in ['zh_CN']:
    path = PO / f'{language}.po'
    if not path.exists():
      path.write_text(catalog(messages, language))
    else:
      subprocess.run(['msgmerge', '--update', '--backup=none', '--no-fuzzy-matching', str(path), str(PO / 'rubbris.pot')], check=True)
  print(f'Extracted {len(messages)} messages. Edit po/zh_CN.po, then run msgfmt --check.')


if __name__ == '__main__':
  main()
