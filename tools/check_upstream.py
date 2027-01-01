"""Audit bilingual option reference coverage. No runtime or type checks."""

import argparse
import csv
import json
from pathlib import Path

SRC = Path(__file__).resolve().parents[1] / "src"


def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key {key}")
        result[key] = value
    return result


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"), object_pairs_hook=unique)


def extra_scope(key):
    # upstream.json is keyed by name, so record the expected scopes here.
    if key in {"listen-fd", "mock-engine", "port", "script", "tokenizer"}:
        return "server"
    if key in {"vision", "vision-exe"}:
        return "model"
    return "engine"


def check(schema):
    groups = {
        "server": schema["properties"]["server"]["properties"],
        "model": schema["$defs"]["modelSettings"]["properties"],
        "engine": schema["$defs"]["engineFlags"]["properties"],
    }
    catalog = read(SRC / "catalog.json")
    extra = read(SRC / "upstream.json")
    en, fr = read(SRC / "english.json"), read(SRC / "aide.json")
    keys = {item["key"] for item in catalog}
    if len(keys) != len(catalog) or keys.intersection(extra):
        raise ValueError("duplicate launcher option")
    for name, entries in [("English", en), ("French", fr), ("JSON", extra)]:
        if entries is not extra and keys != entries.keys():
            raise ValueError(f"{name} translation mismatch {sorted(keys ^ entries.keys())}")
        for key, fields in entries.items():
            size = 4 if entries is extra else 2
            if (not isinstance(fields, list) or len(fields) != size
                    or not all(isinstance(s, str) and s.strip() for s in fields)):
                raise ValueError(f"invalid {name} label or tooltip for {key}")

    expected = {(scope, key) for scope, props in groups.items() for key in props}
    actual = {(item["scope"], item["key"]) for item in catalog}
    actual.update((extra_scope(key), key) for key in extra)
    if expected != actual:
        raise ValueError(f"missing {sorted(expected - actual)}, stale {sorted(actual - expected)}")
    rows = []
    for scope, props in groups.items():
        for key in sorted(props):
            source = "upstream.json" if key in extra else "catalog.json"
            fields = extra[key] if key in extra else en[key] + fr[key]
            rows.append([scope, key, source, *fields])
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("schema", type=Path, help="Path to basalt_config.schema.json")
    parser.add_argument("--csv", type=Path, help="Write the verified option list")
    args = parser.parse_args()
    try:
        rows = check(read(args.schema))
        if args.csv:
            with args.csv.open("w", newline="", encoding="utf-8-sig") as file:
                writer = csv.writer(file)
                writer.writerow(["Scope", "Option", "Reference", "EN label", "EN tooltip",
                                 "FR label", "FR tooltip"])
                writer.writerows(rows)
    except (OSError, KeyError, TypeError, ValueError) as error:
        parser.error(str(error))
    print(f"Verified {len(rows)} scoped schema options with English and French help.")


if __name__ == "__main__":
    main()
