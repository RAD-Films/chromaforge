#!/usr/bin/env python3
"""Add translations for new UI strings to crates/ui-egui/locales/fork/ (the fork's overlay, merged over upstream's).

Usage: python tools/add_translations.py [--replace] tools/translations/<batch>.json  (--replace overwrites keys the fork already has)

A batch is {"messages": {english: {lang: text}}, "formats": {english: {lang: text}}}; `formats` holds the
strings with {placeholders} that go through `tr_format!` (files `<lang>-formats.json`). Every language the app
ships must be present for each string (the script says which are missing and writes nothing then). Existing
keys are left as they are. Files keep their format: sorted keys, 2-space indent, CRLF.
Find what is missing: `cargo test -p lcc-ui-egui --lib i18n::tests::no_language_has_translation_gaps`.
"""
import json, os, sys

LANGS = "cs de es fi fr id it ja ka pl pt-br ru sv uk vi zh-hans zh-hant".split()
DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "ui-egui", "locales", "fork")


def load(path):
    if not os.path.exists(path):
        return {}
    with open(path, encoding="utf-8", newline="") as f:
        return json.loads(f.read())


def save(path, data):
    text = json.dumps(data, ensure_ascii=False, indent=2, sort_keys=True).replace("\n", "\r\n") + "\r\n"
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def main(batch_path, replace=False):
    with open(batch_path, encoding="utf-8") as f:
        batch = json.load(f)
    problems = []
    for kind in ("messages", "formats"):
        for english, by_lang in batch.get(kind, {}).items():
            for lang in LANGS:
                if not by_lang.get(lang):
                    problems.append(f"{kind}: {english!r} lacks {lang}")
            for lang, text in by_lang.items():
                if "\u2014" in text:
                    problems.append(f"{kind}: {english!r} {lang} has an em dash (use a comma, colon or full stop)")
            for lang in by_lang:
                if lang not in LANGS:
                    problems.append(f"{kind}: {english!r} has unknown language {lang}")
    if problems:
        print("\n".join(problems))
        sys.exit(1)
    added = 0
    for kind, suffix in (("messages", ""), ("formats", "-formats")):
        for lang in LANGS:
            path = os.path.join(DIR, f"{lang}{suffix}.json")
            data = load(path)
            for english, by_lang in batch.get(kind, {}).items():
                if replace or english not in data:
                    data[english] = by_lang[lang]
                    added += 1
            save(path, data)
    print(f"added {added} translations")


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if a != "--replace"]
    main(args[0], "--replace" in sys.argv)
