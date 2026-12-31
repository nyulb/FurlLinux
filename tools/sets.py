"""The test data that everybody measures with, and what it is for. `bench/sets.json` lists the sets, tools/corpora.py makes, checks and restores them.

tune    changes may be tried and chosen with these
check   only to see whether a change that was chosen with the others holds here as well: whoever looks at them while choosing spoils them
blind   the last word about a finished change. Nobody takes them by accident: they have to be named, whoever does is written down (blind.txt beside the data), and the tools only
        say what comes out of all of them together, not of which kind

A set with "each" is a folder in which every folder or file is a set of its own, one for each kind of data: wide/csv, wide/ttf and so on. tools/wide.py makes those.
"""
import json, os, subprocess, sys, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def data_folder():
    """Where the sets lie: on an ordinary disk, never in a pool, as programs that are being worked on read them. FURL_DATA says it, or `git config furl.data FOLDER` once for all worktrees."""
    said = os.environ.get("FURL_DATA", "")
    if not said:
        try:
            hidden = {"creationflags": subprocess.CREATE_NO_WINDOW} if os.name == "nt" else {}
            said = subprocess.run(["git", "-C", ROOT, "config", "furl.data"], capture_output=True, text=True, **hidden).stdout.strip()
        except OSError:
            pass  # there is no Git
    return said or os.path.join(ROOT, "target", "data")


DATA = data_folder()
LAB = os.environ.get("FURL_LAB", os.path.join(DATA, "lab"))


def load():
    with open(os.path.join(ROOT, "bench", "sets.json"), encoding="utf-8") as f:
        listed = json.load(f)["sets"]
    out = {}
    for name, s in listed.items():
        root = os.path.join(DATA, s["path"])
        if not s.get("each"):
            out[name] = s
        elif os.path.isdir(root):
            out |= {f"{name}/{os.path.splitext(x)[0]}": dict(s, path=f"{s['path']}/{x}", of=name) for x in sorted(os.listdir(root))}
    return out


def path_of(name, sets=None):
    return os.path.join(DATA, (sets or load())[name]["path"]).replace("\\", "/")


def chosen(names, sets, usual):
    """Sets by name, by the beginning of their names with a star at the end, or by role."""
    if not names:
        return [n for n, s in sets.items() if usual(s) and s["role"] != "blind"]
    out = []
    for word in names.split(","):
        found = [n for n, s in sets.items() if n == word or (word.endswith("*") and n.startswith(word[:-1])) or s["role"] == word or s.get("of") == word]
        if not found:
            raise SystemExit(f"there is no set {word}: {', '.join(sets)}")
        out += [n for n in found if n not in out]
    if any(sets[n]["role"] == "blind" for n in out):
        book = os.path.join(DATA, "blind.txt")
        with open(book, "a", encoding="utf-8") as f:
            f.write(f"{time.strftime('%Y-%m-%d %H:%M')} {' '.join(os.path.basename(x) for x in sys.argv)}\n")
        with open(book, encoding="utf-8") as f:
            print(f"The blind sets are looked at for the {len(f.readlines())}. time. That is for changes that are finished.", file=sys.stderr)
    return out
