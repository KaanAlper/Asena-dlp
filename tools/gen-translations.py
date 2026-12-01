#!/usr/bin/env python3
"""Builds translations/<lang>/LC_MESSAGES/asena-dlp.po and src/i18n_langs.rs.

The English texts are collected from the @tr(...) strings of ui/*.slint and the string literals of the
Rust sources. A text gets a translation when Seal (https://github.com/JunkFood02/Seal, GPL-3.0) has the
very same English string: its resource key gives the translation in each of Seal's languages. Entries
already in a .po file win over Seal's, so hand-written translations (Turkish) survive a regeneration.

Usage: tools/gen-translations.py <path to Seal's app/src/main/res>
"""
import pathlib
import re
import sys
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parent.parent
DOMAIN = "asena-dlp"

# Seal's LocaleLanguageCodeMap (LanguageSettings.kt): our folder code, Seal's values-* folder, and the name
# Seal shows for it (java.util.Locale.getDisplayName(locale), printed by the JDK).
LANGS = [
    ("ar", "values-ar", "العربية"),
    ("az", "values-az", "azərbaycan"),
    ("eu", "values-eu", "euskara"),
    ("be", "values-be", "беларуская"),
    ("bn", "values-bn", "বাংলা"),
    ("ca", "values-ca", "català"),
    ("zh_CN", "values-zh-rCN", "中文 (简体)"),
    ("zh_TW", "values-zh-rTW", "中文 (繁體)"),
    ("hr", "values-hr", "hrvatski"),
    ("cs", "values-cs", "čeština"),
    ("da", "values-da", "dansk"),
    ("nl", "values-nl", "Nederlands"),
    ("fil", "values-fil", "Filipino"),
    ("fr", "values-fr", "français"),
    ("de", "values-de", "Deutsch"),
    ("el", "values-el", "Ελληνικά"),
    ("he", "values-iw", "עברית"),
    ("hi", "values-hi", "हिन्दी"),
    ("hu", "values-hu", "magyar"),
    ("id", "values-in", "Indonesia"),
    ("it", "values-it", "italiano"),
    ("ja", "values-ja", "日本語"),
    ("kn", "values-kn", "ಕನ್ನಡ"),
    ("km", "values-km", "ខ្មែរ"),
    ("ko", "values-ko", "한국어"),
    ("ms", "values-ms", "Melayu"),
    ("ml", "values-ml", "മലയാളം"),
    ("mn", "values-mn", "монгол"),
    ("nb", "values-nb", "norsk bokmål"),
    ("nn", "values-nn", "norsk nynorsk"),
    ("fa", "values-fa", "فارسی"),
    ("pl", "values-pl", "polski"),
    ("pt", "values-pt", "português"),
    ("pt_PT", "values-pt-rPT", "português (Portugal)"),
    ("pt_BR", "values-pt-rBR", "português (Brasil)"),
    ("pa", "values-pa", "ਪੰਜਾਬੀ"),
    ("ru", "values-ru", "русский"),
    ("sr", "values-sr", "српски"),
    ("si", "values-si", "සිංහල"),
    ("es", "values-es", "español"),
    ("sv", "values-sv", "svenska"),
    ("ta", "values-ta", "தமிழ்"),
    ("th", "values-th", "ไทย"),
    ("tr", "values-tr", "Türkçe"),
    ("uk", "values-uk", "українська"),
    ("vi", "values-vi", "Tiếng Việt"),
]


def unescape_slint(s):
    return re.sub(r'\\(.)', lambda m: {"n": "\n", "t": "\t"}.get(m.group(1), m.group(1)), s)


def unescape_rust(s):
    return re.sub(r'\\(.)', lambda m: {"n": "\n", "t": "\t", "0": "\0"}.get(m.group(1), m.group(1)), s)


def unescape_android(s):
    # aapt: \' \" \n \t \@ \? and \\ ; outer double quotes keep whitespace verbatim
    s = s.strip()
    if len(s) >= 2 and s[0] == '"' and s[-1] == '"':
        s = s[1:-1]
    return re.sub(r'\\(.)', lambda m: {"n": "\n", "t": "\t"}.get(m.group(1), m.group(1)), s)


def slint_placeholders(s):
    """Android's %1$s / %2$d (positional) and %s / %d to Slint's {0} / {} ; %% to %."""
    if re.search(r'%\d+\$[sd]', s):
        s = re.sub(r'%(\d+)\$[sd]', lambda m: '{' + str(int(m.group(1)) - 1) + '}', s)
    else:
        s = re.sub(r'%[sd]', '{}', s)
    return s.replace('%%', '%')


def load_strings(path):
    out = {}
    if not path.exists():
        return out
    for el in ET.parse(path).getroot().iter("string"):
        if el.get("translatable") == "false":
            continue
        text = slint_placeholders(unescape_android("".join(el.itertext())))
        if text:
            out[el.get("name")] = text
    return out


def collect_msgids():
    ids = set()
    for f in (ROOT / "ui").glob("*.slint"):
        for m in re.finditer(r'@tr\("((?:[^"\\]|\\.)*)"', f.read_text(encoding="utf-8")):
            ids.add(unescape_slint(m.group(1)))
    for f in (ROOT / "src").glob("*.rs"):
        if f.name == "i18n_langs.rs":
            continue
        for m in re.finditer(r'"((?:[^"\\]|\\.)*)"', f.read_text(encoding="utf-8")):
            ids.add(unescape_rust(m.group(1)))
    return {i for i in ids if i.strip()}


def po_escape(s):
    return s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t")


def read_po(path):
    entries = {}
    if not path.exists():
        return entries
    msgid = msgstr = None
    cur = None

    def unq(line):
        body = line[line.index('"') + 1: line.rindex('"')]
        return re.sub(r'\\(.)', lambda m: {"n": "\n", "t": "\t"}.get(m.group(1), m.group(1)), body)

    for line in path.read_text(encoding="utf-8").splitlines() + [""]:
        if line.startswith("msgid "):
            if msgid and msgstr:
                entries[msgid] = msgstr
            msgid, msgstr, cur = unq(line), None, "id"
        elif line.startswith("msgstr "):
            msgstr, cur = unq(line), "str"
        elif line.startswith('"') and cur:
            if cur == "id":
                msgid += unq(line)
            else:
                msgstr += unq(line)
        elif not line.strip():
            if msgid and msgstr:
                entries[msgid] = msgstr
            msgid = msgstr = cur = None
    return entries


def write_po(path, lang, entries):
    path.parent.mkdir(parents=True, exist_ok=True)
    lines = [
        "# Generated by tools/gen-translations.py from Seal's translations (GPL-3.0).",
        "# Entries already present are kept when the file is regenerated.",
        'msgid ""',
        'msgstr ""',
        '"Content-Type: text/plain; charset=UTF-8\\n"',
        f'"Language: {lang}\\n"',
        "",
    ]
    for k in sorted(entries):
        lines.append(f'msgid "{po_escape(k)}"')
        lines.append(f'msgstr "{po_escape(entries[k])}"')
        lines.append("")
    path.write_text("\n".join(lines), encoding="utf-8")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    res = pathlib.Path(sys.argv[1])
    english = load_strings(res / "values" / "strings.xml")
    # placeholders compared as {} whether numbered or not: "{} selected" matches Seal's "%1$s selected"
    canon = lambda t: re.sub(r'\{\d*\}', '{}', t)
    key_of = {}
    for key, text in english.items():
        key_of.setdefault(canon(text), key)
    msgids = collect_msgids()
    known = [m for m in msgids if canon(m) in key_of]
    print(f"{len(msgids)} texts, {len(known)} with a Seal string")

    written = []
    for code, folder, name in LANGS:
        po = ROOT / "translations" / code / "LC_MESSAGES" / f"{DOMAIN}.po"
        entries = {k: v for k, v in read_po(po).items() if k in msgids}
        seal = load_strings(res / folder / "strings.xml")
        for m in known:
            t = seal.get(key_of[canon(m)])
            if t and m not in entries and t != m:
                entries[m] = t
        if entries:
            write_po(po, code, entries)
            written.append((code, name))
        print(f"{code:6} {len(entries)}")

    rs = [
        "// Generated by tools/gen-translations.py. The languages with a translation file, as Seal lists them.",
        "",
        "pub const LANGUAGES: &[(&str, &str)] = &[",
        '    ("system", "Follow system"),',
        '    ("en", "English"),',
    ]
    rs += [f'    ("{c}", "{n}"),' for c, n in written]
    rs += ["];", "", "pub const PO: &[(&str, &str)] = &["]
    rs += [f'    ("{c}", include_str!("../translations/{c}/LC_MESSAGES/{DOMAIN}.po")),' for c, _ in written]
    rs += ["];", ""]
    (ROOT / "src" / "i18n_langs.rs").write_text("\n".join(rs), encoding="utf-8")


if __name__ == "__main__":
    main()
