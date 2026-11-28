#!/usr/bin/env python3
"""ao-make-testdata — a SOURCE TREE worth protecting.

THE ENGINE OF `aoex util testdata` — no command of its own (user-ruled
2026-11-14: everything is called as `aoex <family> …`): `aoex-util` runs
it as `python3 <this file> …` from the util subtree's `scripts/` (the
install's `$AO_HOME/util/scripts`, a checkout's `util/scripts`), never
from PATH. The command line below is the engine's; callers use the verbs
(`aoex util testdata --target D --scale tiny`, `… edit --edit-step N`,
`… steps`, `--size 20GB`, `change`, `reset`, `mark`, `report`, `check`).

The big sibling of `aoex util testdata source`: where that writes the
standard three-file fixture every pack scenario starts from, this writes
a tree with enough shape and variety to SHOW something — test data is
fleet plumbing rather than any one product's business.

What it writes has SHAPE and VARIETY — several directories, some nested
three deep, an empty directory, an empty file, a symlink, a file whose
mode is not 644, and a spread of real formats: csv, tsv, txt, md, json,
yaml, xlsx (a valid OOXML zip), pdf, png, tar.gz and a binary blob.
That is what makes a browser, a metadata facet map or a restore diff
show anything; a tree of three identical text files proves nothing
about either.

    usage: ao-make-testdata <dir> [--scale tiny|small|demo|big] [--seed N] [--clean]
           ao-make-testdata <dir> --step N        apply edit step N to the tree
           ao-make-testdata --steps               list the edit steps
           ao-make-testdata <dir> --size 20GB [--seed N] [--jobs N] [--clean]
                                                  a VOLUME tree of that size (see VOLUME below)
           ao-make-testdata <dir> --check [--size S --seed N]   is it its manifest's tree?
           ao-make-testdata <dir> --change modify|add|delete|rename|attrs
                                                  one change step of a delta, journalled
           ao-make-testdata <dir> --reset         undo the change steps: the base again
           ao-make-testdata <dir> --change-report what a crawl diff must find now
           ao-make-testdata <dir> --change STEP --round N   … of a later round (N ≥ 2)
           ao-make-testdata <dir> --mark NAME     remember the tree as it is now
           ao-make-testdata <dir> --change-report --since NAME   … since that mark

  tiny   ~40 files, a few KB     every shape, almost no content
  small  ~40 files, ~0.3 MB      enough to browse, fast to pack
  demo   ~55 files, ~3 MB        the default: every type, every shape
  big    ~105 files, ~40 MB      volume — chunking, timings, progress

EVERY FILE TYPE a filesystem has is in the tree (user-ruled): regular
files, directories (one empty, one eight deep), symlinks (relative, to a
directory, absolute, dangling), a hard link, a fifo, a sparse file,
names with spaces and non-ASCII letters, a hidden file, and the mode
bits beyond 644 — setuid, setgid, sticky, 600. Each
is best-effort: a filesystem or a protocol that cannot carry one (an
SMB share has no symlinks, no fifos, no xattrs) gets a tree without it,
and a note says so — that IS what the tree looks like there.

THE EDIT STEPS (`--step N`, N = 1…10) turn a tree into a CHAIN: each
step is one kind of change a delta pack has to catch — content, a
deletion, a move, a mode, a symlink target, an xattr, a hard link, new
files, a touch (mtime only), a type change. A chain of N packages is
the base tree plus steps 1…N-1, so every package count up to ten has
its own distinct history, and the deep check knows what each step did.

Deterministic for a given scale and seed, so a scenario can pack the
same tree twice and compare; `--clean` empties the directory first, so
a re-run is a re-creation rather than an accumulation.
"""
import argparse
import io
import os
import pathlib
import random
import re
import sys
import tarfile
import zipfile

# Words with a domain flavour: prose that reads like the thing being
# protected, so a browse window shows text a reader can place.
WORDS = (
    "package chain container delta restore routing metadata parquet manifest "
    "content blob discovery inventory quarterly revenue region customer "
    "contract renewal forecast variance headcount pipeline retention policy "
    "endpoint operator schedule"
).split()

# scale → how many, and how big. One dial per axis the shape has.
SCALES = {
    "tiny": dict(prose=400, rows=20, logs=2, loglines=20, png=1_000, blob=2_000, months=1),
    "small": dict(prose=8_000, rows=300, logs=4, loglines=200, png=20_000, blob=60_000, months=2),
    "demo": dict(prose=60_000, rows=4_000, logs=12, loglines=1_200, png=240_000, blob=1_200_000, months=3),
    "big": dict(prose=400_000, rows=40_000, logs=40, loglines=8_000, png=2_000_000, blob=12_000_000, months=6),
}


def prose(rnd: random.Random, nbytes: int) -> str:
    out, n = [], 0
    while n < nbytes:
        line = " ".join(rnd.choice(WORDS) for _ in range(rnd.randint(8, 16))) + ".\n"
        out.append(line)
        n += len(line)
    return "".join(out)


def csv(rnd: random.Random, rows: int, cols, header) -> str:
    out = [",".join(header) + "\n"]
    for i in range(rows):
        out.append(",".join(str(c(i)) for c in cols) + "\n")
    return "".join(out)


def xlsx(sheet_rows) -> bytes:
    """A real .xlsx — the minimum OOXML parts a spreadsheet reader needs."""

    def cell(r, c, v):
        ref = f"{chr(ord('A') + c)}{r + 1}"
        if isinstance(v, (int, float)):
            return f'<c r="{ref}"><v>{v}</v></c>'
        return f'<c r="{ref}" t="inlineStr"><is><t>{v}</t></is></c>'

    rows = "".join(
        f'<row r="{i + 1}">' + "".join(cell(i, j, v) for j, v in enumerate(r)) + "</row>"
        for i, r in enumerate(sheet_rows)
    )
    ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
    rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
    pkg = "http://schemas.openxmlformats.org/package/2006/relationships"
    parts = {
        "[Content_Types].xml": (
            '<?xml version="1.0" encoding="UTF-8"?>'
            '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
            '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
            '<Default Extension="xml" ContentType="application/xml"/>'
            '<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-'
            'officedocument.spreadsheetml.sheet.main+xml"/>'
            '<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-'
            'officedocument.spreadsheetml.worksheet+xml"/></Types>'
        ),
        "_rels/.rels": (
            f'<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="{pkg}">'
            f'<Relationship Id="rId1" Type="{rel}/officeDocument" Target="xl/workbook.xml"/>'
            "</Relationships>"
        ),
        "xl/workbook.xml": (
            f'<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="{ns}" xmlns:r="{rel}">'
            '<sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>'
        ),
        "xl/_rels/workbook.xml.rels": (
            f'<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="{pkg}">'
            f'<Relationship Id="rId1" Type="{rel}/worksheet" Target="worksheets/sheet1.xml"/>'
            "</Relationships>"
        ),
        "xl/worksheets/sheet1.xml": (
            f'<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="{ns}">'
            f"<sheetData>{rows}</sheetData></worksheet>"
        ),
    }
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in parts.items():
            # a fixed date, not the clock: the same seed, the same bytes
            z.writestr(zipfile.ZipInfo(name, (2026, 9, 2, 0, 0, 0)), data, compress_type=zipfile.ZIP_DEFLATED)
    return buf.getvalue()


def docx(paragraphs) -> bytes:
    """A real .docx — the minimum WordprocessingML parts a reader needs."""
    body = "".join(
        f"<w:p><w:r><w:t xml:space=\"preserve\">{p}</w:t></w:r></w:p>" for p in paragraphs
    )
    w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
    rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
    pkg = "http://schemas.openxmlformats.org/package/2006/relationships"
    parts = {
        "[Content_Types].xml": (
            '<?xml version="1.0" encoding="UTF-8"?>'
            '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
            '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
            '<Default Extension="xml" ContentType="application/xml"/>'
            '<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-'
            'officedocument.wordprocessingml.document.main+xml"/></Types>'
        ),
        "_rels/.rels": (
            f'<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="{pkg}">'
            f'<Relationship Id="rId1" Type="{rel}/officeDocument" Target="word/document.xml"/>'
            "</Relationships>"
        ),
        "word/document.xml": (
            f'<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="{w}">'
            f"<w:body>{body}</w:body></w:document>"
        ),
    }
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in parts.items():
            # a fixed date, not the clock: the same seed, the same bytes
            z.writestr(zipfile.ZipInfo(name, (2026, 9, 2, 0, 0, 0)), data, compress_type=zipfile.ZIP_DEFLATED)
    return buf.getvalue()


def pdf(title: str, lines) -> bytes:
    """A minimal but valid single-page PDF (no library, no font files)."""
    text = "BT /F1 12 Tf 40 780 Td 14 TL\n" + "".join(
        f'({l.replace("(", "").replace(")", "")}) Tj T*\n' for l in lines
    ) + "ET"
    objs = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources "
        "<< /Font << /F1 5 0 R >> >> /Contents 4 0 R >>",
        f"<< /Length {len(text)} >>\nstream\n{text}\nendstream",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]
    out = f"%PDF-1.4\n% {title}\n"
    offsets = []
    for i, o in enumerate(objs, 1):
        offsets.append(len(out))
        out += f"{i} 0 obj\n{o}\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n"
    out += "".join(f"{o:010d} 00000 n \n" for o in offsets)
    out += f"trailer\n<< /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    return out.encode()


def targz(members) -> bytes:
    """A nested archive — something for an archive browser to open."""
    import gzip
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w") as t:
        for name, data in members:
            b = data.encode() if isinstance(data, str) else data
            info = tarfile.TarInfo(name)
            info.size = len(b)
            info.mtime = 1788000000  # fixed: the tree is deterministic
            t.addfile(info, io.BytesIO(b))
    return gzip.compress(buf.getvalue(), mtime=1788000000)  # the gzip header's time too


def build(S: pathlib.Path, sc: dict, seed: int) -> None:
    rnd = random.Random(seed)

    def write(rel, data, mode=None):
        p = S / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(data) if isinstance(data, str) else p.write_bytes(data)
        if mode:
            p.chmod(mode)

    def blob(n):
        return bytes(rnd.getrandbits(8) for _ in range(n))

    write(
        "inventory.csv",
        csv(rnd, sc["rows"],
            [lambda i: f"SKU-{i:05d}", lambda i: rnd.randint(0, 900),
             lambda i: f"{rnd.uniform(1, 400):.2f}", lambda i: rnd.choice(("EU", "US", "APAC"))],
            ["sku", "qty", "unit_price", "region"]),
    )
    for q in range(1, 5):
        write(f"reports/q{q}.txt", f"Quarterly report Q{q}\n{'=' * 32}\n\n" + prose(rnd, sc["prose"]))
    write("reports/annual.md", "# Annual report\n\n" + prose(rnd, sc["prose"] // 2))
    write("reports/summary.xlsx", xlsx(
        [["region", "q1", "q2", "q3", "q4"]]
        + [[r, *[rnd.randint(10_000, 90_000) for _ in range(4)]] for r in ("EU", "US", "APAC", "LATAM")]))

    for m in range(1, sc["months"] + 1):
        mm = f"{m:02d}"
        write(f"data/2026/{mm}/sales.csv",
              csv(rnd, sc["rows"] // 2,
                  [lambda i, mm=mm: f"2026-{mm}-{(i % 28) + 1:02d}",
                   lambda i: f"CUST-{i % 700:04d}", lambda i: f"{rnd.uniform(50, 9000):.2f}"],
                  ["day", "customer", "amount"]))
        write(f"data/2026/{mm}/notes.md", f"# 2026-{mm}\n\n" + prose(rnd, sc["prose"] // 5))

    write("finance/budget.xlsx", xlsx(
        [["line", "plan", "actual"]]
        + [[f"cost-centre-{i}", rnd.randint(50, 900) * 100, rnd.randint(50, 900) * 100]
           for i in range(1, 25)]))
    write("finance/ledger.tsv", "".join(
        "\t".join((f"2026-{rnd.randint(1, 9):02d}-{rnd.randint(1, 28):02d}",
                   f"ACC-{rnd.randint(1000, 9999)}", f"{rnd.uniform(-5000, 9000):.2f}",
                   rnd.choice(WORDS))) + "\n"
        for _ in range(sc["rows"])))

    write("docs/manual/intro.md", "# Manual\n\n" + prose(rnd, sc["prose"] // 3))
    write("docs/manual/chapter-01.md", "# Chapter 1 — directories\n\n" + prose(rnd, sc["prose"] // 2))
    write("docs/manual/appendix/a1.md", "# Appendix A\n\n" + prose(rnd, sc["prose"] // 4))
    write("docs/manual/images/logo.png", blob(sc["png"] // 3))
    write("docs/manual/images/diagram.png", blob(sc["png"]))
    write("reports/summary.docx", docx(
        ["Quarterly summary"]
        + [prose(rnd, 300).replace("\n", " ") for _ in range(6)]))
    write("docs/manual/policy.docx", docx(
        ["Retention policy", ""]
        + [f"{i}. " + " ".join(rnd.choice(WORDS) for _ in range(12)) for i in range(1, 9)]))
    write("docs/handbook.pdf", pdf("handbook", [
        f"{i:>3}. " + " ".join(rnd.choice(WORDS) for _ in range(9)) for i in range(1, 40)]))
    # a name at the length real trees carry (NAME_MAX is 255; 200 here):
    # a file whose NAME, not content, is the edge — packed and restored whole
    write("docs/" + ("the-quarterly-compliance-review-of-the-shared-document-store-"
                     * 4)[:200] + ".txt", "a long name\n")

    write("config/app.yaml", "listen: 127.0.0.1:7827\nengine: wfen\nretention:\n  days: 30\n"
          + prose(rnd, sc["prose"] // 20))
    write("config/app.json", "{\n" + ",\n".join(f'  "{w}_{i}": {i}' for i, w in enumerate(WORDS)) + "\n}\n")
    # a mode that is NOT 644, so the POSIX facet has something to say
    write("config/secrets.env", "TOKEN=not-a-real-secret\nENDPOINT=https://example.invalid\n", 0o600)

    for i in range(1, sc["logs"] + 1):
        write(f"logs/app-{i:02d}.log", "".join(
            f"2026-09-02 06:{i:02d}:{s % 60:02d} INFO  {rnd.choice(WORDS)} "
            f"id={rnd.randint(1000, 9999)}\n" for s in range(sc["loglines"])))
    write("logs/rotated.log", "")  # an empty file

    write("archive/backup-2026-08.tar.gz", targz([
        ("backup/manifest.txt", "august backup\n" + prose(rnd, sc["prose"] // 10)),
        ("backup/rows.csv", csv(rnd, 400, [lambda i: i, lambda i: rnd.randint(1, 99)], ["n", "v"])),
        ("backup/notes.md", "# august\n\n" + prose(rnd, sc["prose"] // 8)),
    ]))
    write("media/clip.bin", blob(sc["blob"]))

    (S / "empty").mkdir(parents=True, exist_ok=True)  # an empty directory
    # The Link facet — best-effort, like the xattrs below: an SMB share
    # (no unix extensions) refuses a symlink with ENOTSUP, and a tree
    # that simply has no symlink is what that filesystem really looks
    # like. Failing the whole generation there would mean no test data
    # on exactly the protocols worth testing.
    link = S / "docs" / "latest"
    if not link.is_symlink():
        try:
            link.symlink_to("manual/intro.md")
        except OSError as e:
            print(f"note: no symlink on this filesystem ({e.strerror})", file=sys.stderr)

    # EXTENDED ATTRIBUTES — the xattr facet, which is otherwise a column
    # no tree in the tests ever fills. Best-effort: a filesystem that
    # does not carry them (or a mount without user_xattr) simply has
    # none, which is itself worth seeing in a facet map.
    for rel, pairs in (
        ("inventory.csv", {"user.comment": "the demo inventory", "user.owner-team": "finance"}),
        ("docs/handbook.pdf", {"user.doc-id": "HB-2026-09", "user.review": "pending"}),
        ("config/secrets.env", {"user.classification": "restricted"}),
        ("media/clip.bin", {"user.origin": "generated", "user.codec": "none"}),
    ):
        for k, v in pairs.items():
            try:
                os.setxattr(S / rel, k, v.encode())
            except OSError:
                pass

    # EVERY FILE TYPE (user-ruled): what a filesystem can hold, a pack
    # has to carry or say it cannot. Best-effort, one note per kind.
    attempt("hard link", lambda: os.link(S / "finance/ledger.tsv", S / "finance/ledger-hardlink.tsv"),
            skip=(S / "finance/ledger-hardlink.tsv").exists())
    attempt("symlink to a directory", lambda: (S / "docs/pictures").symlink_to("manual/images"),
            skip=(S / "docs/pictures").is_symlink())
    attempt("absolute symlink", lambda: (S / "docs/handbook-abs.pdf").symlink_to(
        (S / "docs/handbook.pdf").resolve()), skip=(S / "docs/handbook-abs.pdf").is_symlink())
    attempt("dangling symlink", lambda: (S / "docs/gone").symlink_to("manual/removed.md"),
            skip=(S / "docs/gone").is_symlink())
    attempt("fifo", lambda: os.mkfifo(S / "logs/events.fifo"), skip=(S / "logs/events.fifo").exists())

    def sparse():
        p = S / "media/sparse.img"
        with open(p, "wb") as f:
            f.seek(max(sc["blob"] * 4, 1 << 20) - 1)
            f.write(b"\0")
    attempt("sparse file", sparse)
    # names a shell has to quote and a wire has to encode
    write("reports/Umsatz Q3 – Süd.csv", csv(rnd, 12, [lambda i: f"R-{i}", lambda i: rnd.randint(1, 99)], ["r", "v"]))
    write("docs/résumé – draft.md", "# Résumé\n\n" + prose(rnd, 200))
    write("data/日本語/売上.csv", csv(rnd, 8, [lambda i: i, lambda i: rnd.randint(100, 999)], ["n", "¥"]))
    write(".hidden/.secret.env", "HIDDEN=1\n")
    write("deep/l1/l2/l3/l4/l5/l6/l7/l8/leaf.txt", "eight directories down\n")
    # the mode bits beyond 644 — the POSIX facet with something to say
    write("bin/run.sh", "#!/bin/sh\necho run\n", 0o755)
    write("bin/setuid-tool", "#!/bin/sh\necho tool\n", 0o4755)
    write("bin/setgid-tool", "#!/bin/sh\necho tool\n", 0o2755)
    (S / "shared").mkdir(parents=True, exist_ok=True)
    attempt("setgid directory", lambda: (S / "shared").chmod(0o2775))
    (S / "tmp").mkdir(parents=True, exist_ok=True)
    attempt("sticky directory", lambda: (S / "tmp").chmod(0o1777))
    write("shared/team-notes.md", "# Team\n\n" + prose(rnd, 120))


def attempt(what: str, fn, skip: bool = False) -> None:
    """One kind of object, best-effort: a filesystem that refuses it gets
    a note, not a failed generation — a tree with no symlink IS what an
    SMB share looks like, and that is worth packing too."""
    if skip:
        return
    try:
        fn()
    except OSError as e:
        print(f"note: no {what} on this filesystem ({e.strerror})", file=sys.stderr)


# ── THE EDIT STEPS: one kind of change per step ─────────────────────
# Each turns the tree into the next package's source. The tuple is
# (what a delta must catch, the edit). Kept small and DISTINCT so the
# deep check can say what each package should hold.
def step_1(S, rnd):
    (S / "config/app.yaml").write_text("listen: 0.0.0.0:7827\nengine: wfen\nretention:\n  days: 45\n")
    (S / "reports/q5.txt").write_text("a fifth quarter\n" * 200)

def step_2(S, rnd):
    (S / "logs/app-01.log").unlink()
    (S / "logs/app-02.log").unlink()

def step_3(S, rnd):
    (S / "docs/manual/appendix").rename(S / "docs/manual/annex")

def step_4(S, rnd):
    (S / "config/app.json").chmod(0o640)

def step_5(S, rnd):
    link = S / "docs/latest"
    if link.is_symlink():
        link.unlink()
        link.symlink_to("manual/chapter-01.md")
    attempt("dangling symlink", lambda: (S / "docs/gone2").symlink_to("nowhere/at-all"))
    if (S / "docs/pictures").is_symlink():
        (S / "docs/pictures").unlink()

def step_6(S, rnd):
    attempt("xattr", lambda: os.setxattr(S / "inventory.csv", "user.comment", b"revised inventory"))
    attempt("xattr", lambda: os.removexattr(S / "docs/handbook.pdf", "user.review"))

def step_7(S, rnd):
    attempt("hard link", lambda: os.link(S / "finance/ledger.tsv", S / "finance/ledger-link2.tsv"))
    with open(S / "media/clip.bin", "ab") as f:
        f.write(bytes(rnd.getrandbits(8) for _ in range(4096)))

def step_8(S, rnd):
    for rel in ("new/2026/09/a.md", "new/2026/09/b.md", "new/Ünïcode ✓.txt"):
        p = S / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(f"# {rel}\n\n" + prose(rnd, 150))

def step_9(S, rnd):
    p = S / "docs/handbook.pdf"
    st = p.stat()
    os.utime(p, ns=(st.st_atime_ns, st.st_mtime_ns + 3_000_000_000))

def step_10(S, rnd):
    import shutil
    d = S / "docs/manual/images"
    if d.is_dir() and not d.is_symlink():
        shutil.rmtree(d)
    d.write_text("the images moved to the media archive\n")
    q4 = S / "reports/q4.txt"
    q4.unlink()
    attempt("symlink", lambda: q4.symlink_to("q1.txt"))

STEPS = [
    ("content", "config/app.yaml rewritten, reports/q5.txt added", step_1),
    ("delete", "logs/app-01.log and logs/app-02.log removed", step_2),
    ("move", "docs/manual/appendix renamed to docs/manual/annex", step_3),
    ("mode", "config/app.json chmod 640 (metadata only)", step_4),
    ("symlink", "docs/latest retargeted, docs/gone2 dangling link added, docs/pictures link removed", step_5),
    ("xattr", "inventory.csv user.comment changed, docs/handbook.pdf user.review removed (metadata only)", step_6),
    ("hardlink", "finance/ledger-link2.tsv hard-linked, media/clip.bin appended", step_7),
    ("add", "new/2026/09/{a,b}.md and new/Ünïcode ✓.txt added", step_8),
    ("touch", "docs/handbook.pdf mtime bumped, content unchanged (metadata only)", step_9),
    ("type", "docs/manual/images directory replaced by a file, reports/q4.txt replaced by a symlink", step_10),
]


def apply_step(S: pathlib.Path, n: int, seed: int) -> str:
    if not 1 <= n <= len(STEPS):
        raise SystemExit(f"error: --step must be 1..{len(STEPS)}")
    kind, what, fn = STEPS[n - 1]
    fn(S, random.Random(seed + n))
    return f"step {n} ({kind}): {what}"


def summary(S: pathlib.Path) -> str:
    files = [p for p in S.rglob("*") if p.is_file() and not p.is_symlink()]
    dirs = [p for p in S.rglob("*") if p.is_dir()]
    links = [p for p in S.rglob("*") if p.is_symlink()]
    total = sum(p.stat().st_size for p in files)
    kinds: dict = {}
    for p in files:
        kinds[p.suffix or "(none)"] = kinds.get(p.suffix or "(none)", 0) + 1
    spread = " ".join(f"{k}×{n}" for k, n in sorted(kinds.items()))
    # only the ones this tool set: every file on an SELinux system
    # carries `security.selinux`, which says nothing about the tree
    xattrs = 0
    for p in files:
        try:
            xattrs += 1 if any(k.startswith("user.") for k in os.listxattr(p)) else 0
        except OSError:
            pass
    hard = sum(1 for p in files if p.stat().st_nlink > 1)
    dangling = sum(1 for p in links if not p.exists())
    special = [p for p in S.rglob("*") if not p.is_symlink() and not p.is_file() and not p.is_dir()]
    sparse = sum(1 for p in files if p.stat().st_blocks * 512 < p.stat().st_size // 2)
    return (f"{len(files)} file(s), {len(dirs)} dir(s), {len(links)} symlink(s) ({dangling} dangling), "
            f"{hard} hard-linked, {len(special)} fifo/special, {sparse} sparse, "
            f"{xattrs} with xattrs, {total / 1e6:.1f} MB\n  {spread}")


# ── VOLUME: a tree of a given SIZE (`--size 20GB`) ───────────────────
# The scales above stop at ~40 MB: enough to show every shape, far too
# little to show what a pack does with REAL VOLUME — thousands of
# containers, a crawl of a quarter of a million entries, multi-gigabyte
# files streamed through, a restore that moves real bytes. `--size`
# writes the every-type tree (scale demo, under `every-type/`) and fills
# the rest of the target with a CORPUS of many file types and sizes:
#
#   large/     a few files of 1–4 GB (at 20GB): a sparse disk image, raw
#              incompressible media, a cluster log, an SQL dump, a csv
#   projects/  medium files (256 KB … 192 MB) of every kind an estate
#              holds: text/csv/json/xml/yaml/sql/html/log, source code,
#              office documents (docx/xlsx/pptx/pdf — valid zip / pdf
#              containers), images (png/jpg), archives (zip/tar.gz/
#              tar.zst), databases (sqlite), parquet, binaries, random
#   small/     very many small files (≥ 200 000 at 20GB): one WIDE
#              directory of 20 000, a fan-out tree, a 64-deep chain;
#              source code, configs, notes, json/yaml, empty files
#   names/     long (255-byte) and unicode names, spaces, specials
#   links/     hard links and symlinks (relative, directory, absolute,
#              dangling)
#   sparse/    sparse files (holes only, data at the end, scattered)
#
# DETERMINISTIC: every byte, name, mode and mtime follows from --seed and
# --size (the mtimes spread over 2026, from the seed). Incompressible
# data is ~15 % of the volume, the rest compresses the way real text
# does — so a chain of it is ~a third of the source, not all of it.
#
# THE MANIFEST (`<dir>.manifest.json`, beside the tree — never inside it,
# so a pack does not carry it): the parameters, the tree's statistics, and
# every change set applied since. `--check` exits 0 when the tree is the
# one the manifest describes (same parameters, same entry count and
# bytes) — a scenario skips the 20 GB generation when it is.
#
# THE CHANGE STEPS (`--change modify|add|delete|rename|attrs`): a delta in
# five separate, recorded parts (~3 % of the data together) — edits (sizes
# change: a same-size rewrite in the same second is invisible to a crawl
# diff), adds, deletes, renames (a directory and single files), modes and
# mtimes. THE STEPS OF A ROUND ARE INDEPENDENT (user 2026-10-29: "these
# can be run in parallel"): every path of the base tree belongs to exactly
# one step, by a fixed partition of path and seed (`owner`; a leaf of the
# fan-out tree with everything below it, so a renamed directory takes its
# files along), so the five may run in any order or all at once and make
# the same tree. Each is deterministic for the base tree and the rounds
# before it, each is JOURNALLED in a journal of its own (`<dir>.undo/
# journal-<step>[-<round>].jsonl`, beside the manifest), so `--reset`
# puts the base back — content, modes, times — and a scenario run twice
# packs the same delta twice. `--change-report` compares the tree with its
# base index: the added · changed · deleted entries a delta must find.
#
# LATER ROUNDS (`--round N`, N ≥ 2; 2026-10-28, for a delta on top of a
# delta — a synthetic full and the increments after it): the five steps
# again, each on paths of its own share no earlier round touched, with a
# seed, a later mtime and an add directory (`changes-N`) of the round's
# own; journalled like round 1, so `--reset` undoes every round. `--mark NAME` saves the tree's
# index as it is now (beside the base index), and `--change-report --since
# NAME` compares the tree with that mark instead of the base: what a delta
# backed up after the mark must find. `--reset` drops the marks.

import fcntl as _fcntl
import hashlib as _hashlib
import json as _json
import shutil as _shutil
import stat as _stat
import subprocess as _subprocess
import time as _time
import zlib as _zlib

VOLUME_VERSION = 1
GB = 1_000_000_000
EPOCH_2026 = 1767225600  # 2026-01-01T00:00:00Z


_SIZE_UNITS = {"B": 1, "KB": 10**3, "MB": 10**6, "GB": 10**9, "TB": 10**12,
               "KIB": 2**10, "MIB": 2**20, "GIB": 2**30, "TIB": 2**40}


def parse_size(s: str) -> int:
    """A size with its unit (the fleet's Bytes reading): KB MB GB TB powers of 1000, KiB MiB GiB TiB
    powers of 1024, B bytes, any case; a bare letter (20G) and a bare number other than 0 are refused."""
    t = s.strip()
    m = re.fullmatch(r"([0-9]+(?:\.[0-9]+)?) ?([A-Za-z]*)", t)
    if not m:
        raise SystemExit(f"error: {s!r} is no size — a number and a unit: KB MB GB TB or KiB MiB GiB TiB (20GB, 2GiB)")
    num, unit = m.group(1), m.group(2).upper()
    if not unit:
        if float(num) == 0:
            return 0
        raise SystemExit(f"error: {s!r} needs a unit — {num}B for bytes, or e.g. {num}MB (10^6 bytes) or {num}MiB (2^20 bytes)")
    if unit in ("K", "M", "G", "T"):
        raise SystemExit(f"error: {s!r} is ambiguous — write {num}{unit}B (powers of 1000) or {num}{unit}iB (powers of 1024)")
    if unit not in _SIZE_UNITS:
        raise SystemExit(f"error: {s!r} is no size — a number and a unit: KB MB GB TB or KiB MiB GiB TiB (20GB, 2GiB)")
    return int(float(num) * _SIZE_UNITS[unit])


class Noise:
    """Incompressible bytes, fast and seeded: two 8 MiB random pools XORed
    at rotating offsets (Python's own generator alone writes ~30 MB/s).
    Two blocks share a run only when both offsets differ by the same
    amount — never, in practice — so no compressor finds a match."""

    POOL = 8 << 20

    def __init__(self, seed: int):
        r = random.Random(seed ^ 0x5EED5EED)
        self.a = r.randbytes(self.POOL)
        self.b = r.randbytes(self.POOL)
        self.r = r

    def block(self, n: int = POOL // 2) -> bytes:
        """n ≤ 4 MiB incompressible bytes: two slices of the pools, XORed,
        at offsets drawn from the CURRENT item's generator (`self.r`, set
        per file), so a file's bytes depend on its own seed alone."""
        n = min(n, self.POOL // 2)
        o1, o2 = self.r.randrange(self.POOL - n + 1), self.r.randrange(self.POOL - n + 1)
        x = int.from_bytes(self.a[o1:o1 + n], "little")
        y = int.from_bytes(self.b[o2:o2 + n], "little")
        return (x ^ y).to_bytes(n, "little")

    def chunks(self, n: int):
        while n > 0:
            b = self.block(n)
            n -= len(b)
            yield b

    def take(self, n: int) -> bytes:
        return b"".join(self.chunks(n))


# Words per domain, so each kind of text reads like its kind.
_NAMES = ("alba berg cora dahl enno frey gala holm ines jarl kira lund mira "
          "nils ora pia quin rosa sven tara ulla vera wim yara zeno").split()
_CITIES = ("Berlin Hamburg Munich Cologne Frankfurt Stuttgart Leipzig Dresden "
           "Vienna Zurich Lyon Milan Madrid Oslo Tokyo Osaka Austin Denver").split()
_LEVELS = ("INFO", "INFO", "INFO", "DEBUG", "WARN", "ERROR")
_IDENT = ("chain package container delta restore route meta parquet manifest blob "
          "inventory ledger order invoice customer region stock price rate span").split()


class Pools:
    """One ~4 MB pool of LINES per text kind, made once from the seed; a
    file of that kind is its header, slices of the pool from seeded
    line-aligned offsets, and its footer. Every line is self-contained
    (a csv row, a json object, an xml element, a yaml flow mapping), so
    the slices keep each format valid."""

    SIZE = 4 << 20

    def __init__(self, seed: int):
        self.seed = seed
        self._p: dict = {}

    def _line(self, kind: str, r: random.Random, i: int) -> str:
        w = lambda k: " ".join(r.choice(WORDS) for _ in range(k))
        day = f"2026-{r.randint(1, 12):02d}-{r.randint(1, 28):02d}"
        t = f"{r.randint(0, 23):02d}:{r.randint(0, 59):02d}:{r.randint(0, 59):02d}"
        if kind == "csv":
            return (f"{i},{day},CUST-{r.randint(1, 99999):05d},{r.choice(_CITIES)},"
                    f"SKU-{r.randint(1, 20000):05d},{r.randint(1, 500)},{r.uniform(0.5, 9999):.2f},{r.choice(_NAMES)}\n")
        if kind == "tsv":
            return f"{day}\tACC-{r.randint(1000, 9999)}\t{r.uniform(-9000, 9000):.2f}\t{w(3)}\n"
        if kind == "log":
            return (f"{day}T{t}.{r.randint(0, 999):03d}Z {r.choice(_LEVELS):5} [{r.choice(_IDENT)}-{r.randint(1, 64)}] "
                    f"req={r.getrandbits(48):012x} {w(r.randint(4, 12))} ms={r.randint(1, 4000)}\n")
        if kind == "jsonl":
            return _json.dumps({"id": i, "day": day, "customer": f"CUST-{r.randint(1, 99999):05d}",
                                "city": r.choice(_CITIES), "amount": round(r.uniform(1, 9999), 2),
                                "tags": [r.choice(WORDS) for _ in range(r.randint(1, 4))],
                                "note": w(r.randint(3, 10))}, ensure_ascii=False) + "\n"
        if kind == "xml":
            return (f'  <record id="{i}" day="{day}" city="{r.choice(_CITIES)}" qty="{r.randint(1, 900)}">'
                    f"<customer>CUST-{r.randint(1, 99999):05d}</customer><note>{w(r.randint(3, 9))}</note></record>\n")
        if kind == "yaml":
            return (f"- {{id: {i}, day: '{day}', host: {r.choice(_IDENT)}-{r.randint(1, 99):02d}, "
                    f"cpu: {r.randint(1, 64)}, mem_gb: {r.choice((4, 8, 16, 32, 64))}, owner: {r.choice(_NAMES)}}}\n")
        if kind == "sql":
            return (f"INSERT INTO orders (id, day, customer, city, amount, note) VALUES ({i}, '{day}', "
                    f"'CUST-{r.randint(1, 99999):05d}', '{r.choice(_CITIES)}', {r.uniform(1, 9999):.2f}, '{w(r.randint(3, 8))}');\n")
        if kind == "html":
            return f"<p class=\"{r.choice(_IDENT)}\">{w(r.randint(8, 20))}.</p>\n"
        if kind == "md":
            return (f"## {w(3).title()}\n" if i % 9 == 0 else f"- {w(r.randint(6, 16))}.\n" if i % 3 == 0
                    else f"{w(r.randint(10, 24)).capitalize()}.\n")
        if kind == "src":
            f = f"{r.choice(_IDENT)}_{r.choice(_IDENT)}_{i}"
            a, b = r.choice(_IDENT), r.choice(_IDENT)
            return (f"    let {a}_{i} = {f}(&{b}, {r.randint(0, 9999)}); // {w(r.randint(2, 8))}\n" if i % 4
                    else f"fn {f}({a}: &str, n: usize) -> usize {{ {a}.len() + n * {r.randint(2, 97)} }}\n")
        return w(r.randint(8, 18)).capitalize() + ".\n"  # txt

    def pool(self, kind: str):
        p = self._p.get(kind)
        if p is None:
            r = random.Random(f"{self.seed}:{kind}")
            lines, n, i = [], 0, 0
            while n < self.SIZE:
                ln = self._line(kind, r, i)
                lines.append(ln)
                n += len(ln.encode())
                i += 1
            data = "".join(lines).encode()
            starts = [0]
            for j, c in enumerate(data):
                if c == 10 and j + 1 < len(data):
                    starts.append(j + 1)
            p = (data, starts)
            self._p[kind] = p
        return p

    def chunks(self, kind: str, n: int, r: random.Random, piece: int = 1 << 20):
        """n bytes (to the line) of `kind`'s lines, from seeded offsets."""
        data, starts = self.pool(kind)
        while n > 0:
            s = starts[r.randrange(len(starts))]
            want = min(n, piece)
            e = data.find(b"\n", s + want - 1)
            e = len(data) if e < 0 else e + 1
            b = data[s:e]
            n -= len(b)
            yield b

    def text(self, kind: str, n: int, r: random.Random) -> bytes:
        return b"".join(self.chunks(kind, n, r, piece=min(n, 1 << 20) or 1))


HEADERS = {
    "csv": (b"id,day,customer,city,sku,qty,amount,rep\n", b""),
    "tsv": (b"day\taccount\tamount\tmemo\n", b""),
    "xml": (b'<?xml version="1.0" encoding="UTF-8"?>\n<records>\n', b"</records>\n"),
    "yaml": (b"# inventory export\nhosts:\n", b""),
    "html": (b"<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>report</title></head><body>\n",
             b"</body></html>\n"),
    "sql": (b"-- dump of the orders table\nCREATE TABLE orders (id INTEGER PRIMARY KEY, day DATE, customer TEXT,"
            b" city TEXT, amount NUMERIC, note TEXT);\nBEGIN;\n", b"COMMIT;\n"),
    "md": (b"# Notes\n\n", b""),
}
# the pool kind behind each extension
TEXT_EXT = {"csv": "csv", "tsv": "tsv", "log": "log", "jsonl": "jsonl", "xml": "xml", "yaml": "yaml",
            "sql": "sql", "html": "html", "md": "md", "txt": "txt"}
SRC_EXT = {"rs": "//", "py": "#", "c": "//", "h": "//", "go": "//", "java": "//", "js": "//",
           "ts": "//", "sh": "#", "toml": "#"}


class Volume:
    def __init__(self, root: pathlib.Path, seed: int):
        self.root = root
        self.seed = seed
        self.noise = Noise(seed)
        self.pools = Pools(seed)
        self.mt = random.Random(f"{seed}:mtime")
        self.written = 0
        self.notes: set = set()

    # ── writing ──
    def _done(self, p: pathlib.Path, mode: int = 0o644):
        os.chmod(p, mode)
        t = EPOCH_2026 + self.mt.randrange(300 * 86400)
        os.utime(p, (t, t))

    def write(self, rel, data, mode: int = 0o644):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        with open(p, "wb") as f:
            if isinstance(data, (bytes, bytearray)):
                f.write(data)
                self.written += len(data)
            else:
                for c in data:
                    f.write(c)
                    self.written += len(c)
        self._done(p, mode)
        return p

    def text_file(self, rel, kind: str, n: int, r: random.Random, mode: int = 0o644):
        head, foot = HEADERS.get(kind, (b"", b""))
        if kind == "json":  # a whole JSON document, not lines
            recs = []
            body = self.pools.text("jsonl", max(n - 32, 64), r).decode()
            recs = ",\n  ".join(l for l in body.splitlines() if l)
            return self.write(rel, ('{"export": "orders", "records": [\n  ' + recs + "\n]}\n").encode(), mode)
        pk = TEXT_EXT.get(kind, kind)

        def gen():
            yield head
            yield from self.pools.chunks(pk, max(n - len(head) - len(foot), 1), r)
            yield foot
        return self.write(rel, gen(), mode)

    def src_file(self, rel, ext: str, n: int, r: random.Random):
        c = SRC_EXT.get(ext, "#")
        head = (f"{c} {rel}\n{c} generated by ao-make-testdata (seed {self.seed})\n").encode()
        return self.write(rel, head + self.pools.text("src", max(n - len(head), 1), r),
                          0o755 if ext == "sh" else 0o644)

    # ── formats ──
    def png_bytes(self, n: int) -> bytes:
        """A valid PNG of random pixels, stored deflate: ~n bytes."""
        w = 512
        h = max(1, n // (w * 3 + 1))
        raw = bytearray()
        rowsrc = self.noise.take(h * w * 3)
        for y in range(h):
            raw += b"\x00" + rowsrc[y * w * 3:(y + 1) * w * 3]

        def chunk(t, d):
            return len(d).to_bytes(4, "big") + t + d + (_zlib.crc32(t + d) & 0xFFFFFFFF).to_bytes(4, "big")
        ihdr = w.to_bytes(4, "big") + h.to_bytes(4, "big") + bytes((8, 2, 0, 0, 0))
        return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", _zlib.compress(bytes(raw), 0)) + chunk(b"IEND", b"")

    def jpg_bytes(self, n: int):
        try:
            from PIL import Image  # noqa: F401
        except ImportError:
            self.notes.add("no PIL: jpg files written as png")
            return None
        from PIL import Image
        w = 1024
        h = max(8, int(n * 1.6) // (w * 3))
        img = Image.frombytes("RGB", (w, h), self.noise.take(w * h * 3))
        b = io.BytesIO()
        img.save(b, "JPEG", quality=85)
        return b.getvalue()

    def zip_bytes(self, parts, r: random.Random, media_n: int = 0, media_dir: str = "media") -> bytes:
        b = io.BytesIO()
        with zipfile.ZipFile(b, "w", zipfile.ZIP_DEFLATED) as z:
            for name, data in parts.items():
                zi = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
                zi.compress_type = zipfile.ZIP_DEFLATED
                z.writestr(zi, data)
            k = 1
            while media_n > 0:
                m = min(media_n, 8 << 20)
                zi = zipfile.ZipInfo(f"{media_dir}/image{k}.png", (2026, 1, 1, 0, 0, 0))
                zi.compress_type = zipfile.ZIP_STORED
                z.writestr(zi, self.png_bytes(m))
                media_n -= m
                k += 1
        return b.getvalue()

    def docx(self, n, r):
        paras = self.pools.text("txt", min(max(n // 8, 2000), 2 << 20), r).decode().splitlines()
        base = docx(paras)
        with zipfile.ZipFile(io.BytesIO(base)) as z:
            parts = {i.filename: z.read(i) for i in z.infolist()}
        return self.zip_bytes(parts, r, media_n=max(0, n - len(base) - 4096), media_dir="word/media")

    def xlsx(self, n, r):
        rows = [["id", "day", "customer", "city", "amount"]]
        for line in self.pools.text("csv", min(max(n // 3, 4000), 4 << 20), r).decode().splitlines():
            c = line.split(",")
            rows.append([int(c[0]), c[1], c[2], c[3], float(c[6])])
        b = xlsx(rows)
        if len(b) < n:  # a workbook with pictures: xl/media
            with zipfile.ZipFile(io.BytesIO(b)) as z:
                parts = {i.filename: z.read(i) for i in z.infolist()}
            b = self.zip_bytes(parts, r, media_n=n - len(b), media_dir="xl/media")
        return b

    def pptx(self, n, r):
        P = "http://schemas.openxmlformats.org/presentationml/2006/main"
        A = "http://schemas.openxmlformats.org/drawingml/2006/main"
        R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
        PK = "http://schemas.openxmlformats.org/package/2006/relationships"
        CT = "application/vnd.openxmlformats-officedocument.presentationml"
        nslides = max(1, min(40, n // (1 << 20) + 1))
        x = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        parts = {
            "[Content_Types].xml": x + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
            '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
            '<Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/>'
            f'<Override PartName="/ppt/presentation.xml" ContentType="{CT}.presentation.main+xml"/>'
            f'<Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="{CT}.slideMaster+xml"/>'
            f'<Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="{CT}.slideLayout+xml"/>'
            '<Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>'
            + "".join(f'<Override PartName="/ppt/slides/slide{i}.xml" ContentType="{CT}.slide+xml"/>' for i in range(1, nslides + 1))
            + "</Types>",
            "_rels/.rels": x + f'<Relationships xmlns="{PK}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="ppt/presentation.xml"/></Relationships>',
            "ppt/presentation.xml": x + f'<p:presentation xmlns:a="{A}" xmlns:r="{R}" xmlns:p="{P}">'
            '<p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>'
            + "".join(f'<p:sldId id="{255 + i}" r:id="rId{i + 1}"/>' for i in range(1, nslides + 1))
            + '</p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>',
            "ppt/_rels/presentation.xml.rels": x + f'<Relationships xmlns="{PK}">'
            f'<Relationship Id="rId1" Type="{R}/slideMaster" Target="slideMasters/slideMaster1.xml"/>'
            + "".join(f'<Relationship Id="rId{i + 1}" Type="{R}/slide" Target="slides/slide{i}.xml"/>' for i in range(1, nslides + 1))
            + f'<Relationship Id="rId{nslides + 2}" Type="{R}/theme" Target="theme/theme1.xml"/></Relationships>',
            "ppt/slideMasters/slideMaster1.xml": x + f'<p:sldMaster xmlns:a="{A}" xmlns:r="{R}" xmlns:p="{P}"><p:cSld><p:spTree>'
            '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>'
            '<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" '
            'accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>'
            '<p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>',
            "ppt/slideMasters/_rels/slideMaster1.xml.rels": x + f'<Relationships xmlns="{PK}">'
            f'<Relationship Id="rId1" Type="{R}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>'
            f'<Relationship Id="rId2" Type="{R}/theme" Target="../theme/theme1.xml"/></Relationships>',
            "ppt/slideLayouts/slideLayout1.xml": x + f'<p:sldLayout xmlns:a="{A}" xmlns:r="{R}" xmlns:p="{P}"><p:cSld><p:spTree>'
            '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld></p:sldLayout>',
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels": x + f'<Relationships xmlns="{PK}">'
            f'<Relationship Id="rId1" Type="{R}/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>',
            "ppt/theme/theme1.xml": x + f'<a:theme xmlns:a="{A}" name="demo"><a:themeElements>'
            '<a:clrScheme name="demo"><a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>'
            '<a:dk2><a:srgbClr val="1F2937"/></a:dk2><a:lt2><a:srgbClr val="F3F4F6"/></a:lt2>'
            + "".join(f'<a:accent{i}><a:srgbClr val="{c}"/></a:accent{i}>' for i, c in enumerate(("2563EB", "16A34A", "D97706", "DC2626", "7C3AED", "0891B2"), 1))
            + '<a:hlink><a:srgbClr val="2563EB"/></a:hlink><a:folHlink><a:srgbClr val="7C3AED"/></a:folHlink></a:clrScheme>'
            '<a:fontScheme name="demo"><a:majorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont>'
            '<a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme>'
            '<a:fmtScheme name="demo"><a:fillStyleLst><a:noFill/><a:noFill/><a:noFill/></a:fillStyleLst>'
            '<a:lnStyleLst><a:ln/><a:ln/><a:ln/></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle>'
            '<a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>'
            '<a:bgFillStyleLst><a:noFill/><a:noFill/><a:noFill/></a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>',
        }
        per = max(0, n - 20000) // nslides
        for i in range(1, nslides + 1):
            title = " ".join(r.choice(WORDS) for _ in range(4)).title()
            body = self.pools.text("txt", 600, r).decode().replace("&", "and").replace("<", "").splitlines()[0][:400]
            parts[f"ppt/slides/slide{i}.xml"] = x + f'<p:sld xmlns:a="{A}" xmlns:r="{R}" xmlns:p="{P}"><p:cSld><p:spTree>' \
                '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>' \
                f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/>' \
                f'<p:txBody><a:bodyPr/><a:p><a:r><a:t>{title}</a:t></a:r></a:p><a:p><a:r><a:t>{body}</a:t></a:r></a:p></p:txBody></p:sp>' \
                + (f'<p:pic><p:nvPicPr><p:cNvPr id="3" name="Picture"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
                   f'<p:blipFill><a:blip r:embed="rId2"/></p:blipFill><p:spPr/></p:pic>' if per else "") \
                + '</p:spTree></p:cSld></p:sld>'
            parts[f"ppt/slides/_rels/slide{i}.xml.rels"] = x + f'<Relationships xmlns="{PK}">' \
                f'<Relationship Id="rId1" Type="{R}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>' \
                + (f'<Relationship Id="rId2" Type="{R}/image" Target="../media/image{i}.png"/>' if per else "") + "</Relationships>"
        b = io.BytesIO()
        with zipfile.ZipFile(b, "w", zipfile.ZIP_DEFLATED) as z:
            for name, data in parts.items():
                z.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), data, compress_type=zipfile.ZIP_DEFLATED)
            if per:
                for i in range(1, nslides + 1):
                    z.writestr(zipfile.ZipInfo(f"ppt/media/image{i}.png", (2026, 1, 1, 0, 0, 0)), self.png_bytes(per),
                               compress_type=zipfile.ZIP_STORED)
        return b.getvalue()

    def pdf(self, n, r):
        """A valid multi-page PDF: text pages, plus an embedded file (the
        attachment that makes a real PDF big) up to n bytes."""
        lines = self.pools.text("txt", min(max(n // 10, 3000), 1 << 20), r).decode().replace("(", "").replace(")", "").replace("\\", "").splitlines()
        pages = [lines[i:i + 48] for i in range(0, len(lines), 48)][:200] or [["empty"]]
        objs = ["<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(data.bin) 4 0 R] >> >> >>",
                None, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
        att = max(0, n - 4000 * len(pages) - 2000)
        blob = self.noise.take(att)
        objs.append("<< /Type /Filespec /F (data.bin) /EF << /F 5 0 R >> >>")
        objs.append((f"<< /Type /EmbeddedFile /Length {len(blob)} >>\nstream\n".encode(), blob, b"\nendstream"))
        kids = []
        for pg in pages:
            text = "BT /F1 9 Tf 36 806 Td 11 TL\n" + "".join(f"({l[:110]}) Tj T*\n" for l in pg) + "ET"
            objs.append(f"<< /Length {len(text.encode('latin-1', 'replace'))} >>\nstream\n{text}\nendstream")
            objs.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {len(objs)} 0 R >>")
            kids.append(len(objs))
        objs[1] = f"<< /Type /Pages /Kids [{' '.join(f'{k} 0 R' for k in kids)}] /Count {len(kids)} >>"
        out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
        offs = []
        for i, o in enumerate(objs, 1):
            offs.append(len(out))
            out += f"{i} 0 obj\n".encode()
            if isinstance(o, tuple):
                for part in o:
                    out += part
            else:
                out += o.encode("latin-1", "replace")
            out += b"\nendobj\n"
        xref = len(out)
        out += f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n".encode()
        out += "".join(f"{o:010d} 00000 n \n" for o in offs).encode()
        out += f"trailer\n<< /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
        return bytes(out)

    def archive(self, path: pathlib.Path, kind: str, n: int, r: random.Random):
        """zip · tar.gz · tar.zst: text members (the part that compresses)
        and a random one (the part that does not) — ~n bytes."""
        text_in = min(n * 2, 48 << 20)
        members = [(f"export/part-{k:03d}.{ext}", self.pools.text(ext if ext != "txt" else "txt", text_in // 3, r))
                   for k, ext in enumerate(("csv", "log", "jsonl"))]
        rnd_n = max(0, n - text_in // 5)
        members.append(("export/blob.bin", self.noise.take(rnd_n)))
        path.parent.mkdir(parents=True, exist_ok=True)
        if kind == "zip":
            with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=1) as z:
                for name, data in members:
                    zi = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
                    z.writestr(zi, data, compress_type=zipfile.ZIP_STORED if name.endswith(".bin") else zipfile.ZIP_DEFLATED)
        else:
            tb = io.BytesIO()
            with tarfile.open(fileobj=tb, mode="w") as t:
                for name, data in members:
                    ti = tarfile.TarInfo(name)
                    ti.size, ti.mtime, ti.mode = len(data), EPOCH_2026, 0o644
                    t.addfile(ti, io.BytesIO(data))
            raw = tb.getvalue()
            if kind == "tar.gz":
                import gzip
                path.write_bytes(gzip.compress(raw, compresslevel=1, mtime=EPOCH_2026))
            else:
                zstd = _shutil.which("zstd")
                if zstd:
                    _subprocess.run([zstd, "-q", "-f", "-3", "-T0", "-o", str(path)], input=raw, check=True)
                else:
                    self.notes.add("no zstd: .tar.zst written as .tar")
                    path = path.with_suffix("")
                    path.write_bytes(raw)
        self.written += path.stat().st_size
        self._done(path)

    def sqlite(self, path: pathlib.Path, n: int, r: random.Random):
        import sqlite3
        path.parent.mkdir(parents=True, exist_ok=True)
        if path.exists():
            path.unlink()
        db = sqlite3.connect(path)
        db.execute("PRAGMA journal_mode=OFF")
        db.execute("PRAGMA synchronous=OFF")
        db.execute("CREATE TABLE orders (id INTEGER PRIMARY KEY, day TEXT, customer TEXT, city TEXT, qty INTEGER, amount REAL, note TEXT)")
        db.execute("CREATE TABLE customers (id TEXT PRIMARY KEY, name TEXT, city TEXT)")
        db.executemany("INSERT INTO customers VALUES (?,?,?)",
                       [(f"CUST-{i:05d}", f"{r.choice(_NAMES)} {r.choice(_NAMES)}", r.choice(_CITIES)) for i in range(1, 2001)])
        i = 0
        while True:
            rows = []
            for line in self.pools.text("csv", 2 << 20, r).decode().splitlines():
                c = line.split(",")
                i += 1
                rows.append((i, c[1], c[2], c[3], int(c[5]), float(c[6]), c[7] + " " + c[4]))
            db.executemany("INSERT INTO orders VALUES (?,?,?,?,?,?,?)", rows)
            db.commit()
            if path.stat().st_size >= n:
                break
        db.execute("CREATE INDEX orders_day ON orders(day)")
        db.commit()
        db.close()
        self.written += path.stat().st_size
        self._done(path)

    def parquet(self, path: pathlib.Path, n: int, r: random.Random) -> bool:
        try:
            import pyarrow as pa
            import pyarrow.parquet as pq
        except ImportError:
            self.notes.add("no pyarrow: parquet files written as csv")
            return False
        path.parent.mkdir(parents=True, exist_ok=True)
        writer = None
        rid = 0
        while True:
            lines = self.pools.text("csv", 4 << 20, r).decode().splitlines()
            cols = list(zip(*(l.split(",") for l in lines)))
            rid0 = rid
            rid += len(lines)
            t = pa.table({
                "id": pa.array(range(rid0, rid), pa.int64()),
                "day": pa.array(cols[1]), "customer": pa.array(cols[2]), "city": pa.array(cols[3]),
                "sku": pa.array(cols[4]), "qty": pa.array([int(x) for x in cols[5]], pa.int32()),
                "amount": pa.array([float(x) for x in cols[6]]), "rep": pa.array(cols[7]),
            })
            if writer is None:
                writer = pq.ParquetWriter(str(path), t.schema, compression="snappy")
            writer.write_table(t)
            if path.stat().st_size >= n or rid * 30 > n * 4:
                break
        writer.close()
        self.written += path.stat().st_size
        self._done(path)
        return True

    def sparse(self, rel, size: int, extents, mode: int = 0o644):
        """`size` bytes apparent, data only at the (offset, bytes) extents."""
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        with open(p, "wb") as f:
            f.truncate(size)
            for off, data in extents:
                f.seek(off)
                f.write(data)
        self.written += size
        self._done(p, mode)


# the medium mix: (extension, share of the medium budget, cap per file)
MEDIUM_MIX = [
    ("csv", 0.15, 192 << 20), ("log", 0.13, 192 << 20), ("txt", 0.04, 64 << 20), ("md", 0.02, 16 << 20),
    ("jsonl", 0.04, 128 << 20), ("json", 0.02, 16 << 20), ("xml", 0.04, 96 << 20), ("yaml", 0.02, 16 << 20),
    ("sql", 0.05, 192 << 20), ("html", 0.02, 32 << 20), ("tsv", 0.02, 64 << 20),
    ("src", 0.04, 16 << 20),
    ("sqlite", 0.10, 256 << 20), ("parquet", 0.06, 128 << 20),
    ("docx", 0.02, 48 << 20), ("xlsx", 0.02, 32 << 20), ("pptx", 0.02, 64 << 20), ("pdf", 0.02, 64 << 20),
    ("png", 0.02, 24 << 20), ("jpg", 0.02, 24 << 20),
    ("zip", 0.02, 96 << 20), ("tar.gz", 0.01, 64 << 20), ("tar.zst", 0.01, 64 << 20),
    ("so", 0.02, 64 << 20), ("dat", 0.01, 128 << 20),
    ("img", 0.03, 512 << 20),  # sparse
]
TEAMS = ("finance", "sales", "engineering", "research", "operations", "legal", "marketing", "hr")
SMALL_MIX = [  # (extension, weight)
    ("rs", 8), ("py", 8), ("c", 4), ("h", 3), ("go", 3), ("java", 3), ("js", 4), ("ts", 3), ("sh", 2), ("toml", 2),
    ("md", 8), ("txt", 7), ("json", 6), ("jsonl", 2), ("yaml", 6), ("xml", 4), ("csv", 6), ("html", 3), ("log", 4),
    ("bin", 2), ("png", 2), ("empty", 1),
]


def _log_uniform(r: random.Random, lo: int, hi: int) -> int:
    import math
    return int(math.exp(r.uniform(math.log(lo), math.log(hi))))


NAMES_SET = ("names/" + "l" * 251 + ".txt",
             "names/" + "ü" * 125 + ".md",  # 250 bytes of UTF-8 in 125 letters
             "names/日本語のファイル名 — 報告書.txt", "names/Ελληνικά αρχεία.csv", "names/Кириллица отчёт.md",
             "names/عربي ملف.txt", "names/emoji 📦🔒✅.txt", "names/combining é vs é.txt",
             "names/ leading space.txt", "names/trailing space .txt", "names/-dash-first.txt",
             "names/sp ec #%&()[]{}'!@$+=,;~.txt", "names/back\\slash.txt", "names/q?mark*star.txt",
             "names/.hidden-file", "names/.hidden-dir/inside.txt",
             "names/UPPER.TXT", "names/upper.txt", "names/no-extension", "names/many.dots.in.the.name.tar.gz.txt")


# ── THE LAYOUT: what the corpus is made of (2026-10-28, `aoex util testdata`) ──
# Every knob is optional; a knob not given draws exactly what the generator
# always drew, so a tree made without any keeps its manifest (and --check).
MIX_GROUPS = {
    "text": ("txt", "md", "csv", "tsv", "json", "jsonl", "yaml", "xml", "html", "log", "sql", "toml"),
    "source": ("rs", "py", "c", "h", "go", "java", "js", "ts", "sh", "src"),
    "binary": ("bin", "so", "dat"),
    "image": ("png", "jpg"),
    "office": ("docx", "xlsx", "pptx", "pdf"),
    "archive": ("zip", "tar.gz", "tar.zst"),
    "database": ("sqlite", "parquet"),
}
# kinds that are no extension: the shapes of the tree
MIX_SHAPES = ("sparse", "empty", "hardlink", "symlink", "names", "deep", "every-type")


def mix_kinds() -> list:
    exts = {e for e, _ in SMALL_MIX} | {e for e, _, _ in MEDIUM_MIX}
    return sorted(exts | set(MIX_GROUPS) | set(MIX_SHAPES))


def parse_mix(spec: str) -> dict:
    """`kind=weight,…` — a weight MULTIPLIES the kind's default amount (1 =
    as always, 0 = none, 3 = three times as many); a kind is an extension
    (csv, docx, sqlite …), a group (text source binary image office archive
    database) or a shape (sparse empty hardlink symlink names deep
    every-type). An extension's own weight wins over its group's."""
    out = {}
    known = set(mix_kinds())
    for part in (x.strip() for x in spec.split(",") if x.strip()):
        k, sep, w = part.partition("=")
        k = k.strip().lower()
        if not sep or k not in known:
            raise SystemExit(f"error: --mix {part!r}: kind=weight with a kind of: {', '.join(mix_kinds())}")
        try:
            v = float(w)
        except ValueError:
            raise SystemExit(f"error: --mix {part!r}: the weight is a number (0, 0.5, 1, 3)")
        if v < 0:
            raise SystemExit(f"error: --mix {part!r}: a weight is 0 or more")
        out[k] = v
    return out


def parse_dist(spec: str) -> dict:
    """`small=S,medium=M,large=L` — the shares of the bytes (normalized)."""
    out = {}
    for part in (x.strip() for x in spec.split(",") if x.strip()):
        k, sep, w = part.partition("=")
        k = k.strip().lower()
        if not sep or k not in ("small", "medium", "large"):
            raise SystemExit(f"error: --size-distribution {part!r}: small=S,medium=M,large=L (shares of the bytes)")
        try:
            out[k] = float(w)
        except ValueError:
            raise SystemExit(f"error: --size-distribution {part!r}: a share is a number")
        if out[k] < 0:
            raise SystemExit(f"error: --size-distribution {part!r}: a share is 0 or more")
    t = sum(out.values())
    if not out or t <= 0:
        raise SystemExit("error: --size-distribution: give at least one share above 0")
    return {k: out.get(k, 0.0) / t for k in ("small", "medium", "large")}


class Layout:
    """The layout knobs of a volume tree; `params()` names only those given."""

    def __init__(self, small_files: int = 0, small_max: int = 0, medium_max: int = 0, files: int = 0,
                 mix: str = "", dist: str = "", depth: int = 0):
        self.small_files, self.small_max, self.medium_max, self.files = small_files, small_max, medium_max, files
        self.mix_spec = ",".join(f"{k}={v:g}" for k, v in sorted(parse_mix(mix).items())) if mix else ""
        self.mix = parse_mix(self.mix_spec) if self.mix_spec else {}
        self.dist = parse_dist(dist) if dist else None
        self.dist_spec = ",".join(f"{k}={v:.4g}" for k, v in self.dist.items()) if self.dist else ""
        self.depth = depth

    def w(self, kind: str) -> float:
        """the multiplier of a kind: its own, else its group's, else 1"""
        if kind in self.mix:
            return self.mix[kind]
        for g, members in MIX_GROUPS.items():
            if kind in members and g in self.mix:
                return self.mix[g]
        return 1.0

    def params(self) -> dict:
        return {**({"small_max": self.small_max} if self.small_max else {}),
                **({"medium_max": self.medium_max} if self.medium_max else {}),
                **({"files": self.files} if self.files else {}),
                **({"mix": self.mix_spec} if self.mix_spec else {}),
                **({"size_distribution": self.dist_spec} if self.dist_spec else {}),
                **({"depth": self.depth} if self.depth else {})}


def _small_cap(mean: float) -> int:
    """the cap c of a log-uniform draw over [48, c] whose mean is `mean`"""
    import math
    lo, hi = 64.0, float(64 << 20)
    m = lambda c: (c - 48) / math.log(c / 48)
    if m(lo) >= mean:
        return int(lo)
    for _ in range(80):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if m(mid) < mean else (lo, mid)
    return int(lo)


def plan_volume(total: int, seed: int, small_files: int, small_max: int = 0, medium_max: int = 0,
                lay: "Layout" = None) -> list:
    """THE PLAN: every file of the corpus as (op, rel, size, arg, mode),
    drawn from the seed in a fixed order. The LAYOUT (`lay`, every knob
    optional) says what it is made of: `small_max` / `medium_max` cap the
    drawn size of a small / a medium file (more files of the same bytes),
    `mix` weighs the kinds, `dist` shares the bytes between small, medium
    and large files, `depth` is the deep chain's. A knob not given draws
    exactly what the generator always drew. Executing an item depends on
    the item alone (its own generator, seeded by its path), so the plan
    can be written by any number of workers and comes out the same."""
    lay = lay or Layout(small_files, small_max, medium_max)
    small_files, small_max, medium_max = lay.small_files, lay.small_max, lay.medium_max
    r = random.Random(f"{seed}:volume")
    f = total / (20 * GB)
    items = []
    # the large files' scale: the volume's (f), or their share of the bytes
    g = f if lay.dist is None else lay.dist["large"] * total / (7.5 * (1 << 30))
    big = lambda b: max(8 << 20, int(b * g))
    # large: a few files of 1–4 GB at 20GB
    disk = big(2 << 30)
    # a VM's disk: a REAL xfs filesystem image (sparse) — what a filesystem
    # check of a restore (prot's rst-rcv, `recover --type fs`) has to find
    # clean; where mkfs.xfs is not there, a sparse image of scattered data
    items.append(("xfs-image", "large/vm-disk-01.img", max(disk, 320 << 20),
                  sorted(((r.randrange(0, max(1, disk - (4 << 20))) & ~0xFFF), 1 << 20, "noise" if k % 2 else "log")
                         for k in range(48)), 0o644))
    items.append(("noise", "large/media-master-01.raw", big(1 << 30), None, 0o644))
    items.append(("text", "large/app-cluster-2026.log", big(2 << 30), "log", 0o644))
    items.append(("text", "large/warehouse-dump-2026.sql", big(int(1.5 * (1 << 30))), "sql", 0o640))
    items.append(("text", "large/telemetry-2026.csv", big(1 << 30), "csv", 0o644))
    # small: very many small files — a wide directory, a fan-out tree, a deep chain
    n_small = small_files if small_files > 0 else max(2000, int(220_000 * f))
    if lay.mix:
        exts = [e for e, w in SMALL_MIX for _ in range(round(w * lay.w(e) * 4))]
        if not exts:
            raise SystemExit("error: --mix leaves no kind for the small files (give one a weight above 0)")
    else:
        exts = [e for e, w in SMALL_MIX for _ in range(w)]
    wide = min(20_000, n_small // 10)
    deep = lay.depth or 64
    if lay.w("deep") == 0:
        deep = 0
    n_small = max(n_small, deep + 1)
    if lay.dist is not None and not small_max:
        # the small files' share of the bytes sets how large one is drawn
        small_max = _small_cap(max(48.0, lay.dist["small"] * total / max(1, n_small - deep)))
    leaves = [f"small/tree/{a:02x}/{b:x}/{c}" for a in range(32) for b in range(16) for c in "abcdefgh"]
    modes = (0o644,) * 12 + (0o600, 0o640, 0o444)
    for i in range(n_small - deep):
        d = "small/wide" if i < wide else leaves[(i - wide) % len(leaves)]
        ext = r.choice(exts)
        name = f"{r.choice(_IDENT)}-{r.choice(_IDENT)}-{i:06d}"
        n = _log_uniform(r, 48, small_max or (32 << 10))
        mode = r.choice(modes)
        if ext == "empty":
            items.append(("empty", f"{d}/{name}.txt", 0, None, 0o644))
        elif ext in SRC_EXT:
            items.append(("src", f"{d}/{name}.{ext}", n, ext, 0o755 if ext == "sh" else 0o644))
        elif ext == "bin":
            items.append(("noise", f"{d}/{name}.bin", n, None, 0o644))
        elif ext == "png":
            items.append(("png", f"{d}/{name}.png", max(n, 2000), None, 0o644))
        else:
            items.append(("text", f"{d}/{name}.{ext}", n, ext, mode))
    d = "small/deep"
    for k in range(1, deep + 1):
        d += f"/level-{k:02d}"
        items.append(("text", f"{d}/at-depth-{k:02d}.txt", 40 + k, "txt", 0o644))
    if lay.w("names") > 0:
        for rel in NAMES_SET:
            items.append(("text", rel, r.randint(10, 4000), "txt", 0o644))
    # medium: every kind, 256 KB … its cap
    sparse_on = lay.w("sparse") > 0
    planned = sum(it[2] for it in items) + 3 * (1 << 20)
    budget = max(0, total - planned - (int(900_000_000 * f) if sparse_on else 0))  # the sparse/ files below
    shares = {ext: share for ext, share, _ in MEDIUM_MIX}
    if lay.mix:
        w = {ext: share * lay.w("sparse" if ext == "img" else ext) for ext, share in shares.items()}
        t = sum(w.values())
        shares = {ext: v * sum(shares.values()) / t for ext, v in w.items()} if t > 0 else {e: 0.0 for e in w}
    med = []
    for ext, _share, cap in MEDIUM_MIX:
        share = shares[ext]
        left = int(budget * share)
        while left > 0:
            n = min(_log_uniform(r, 256 << 10, medium_max or (192 << 20)), cap, max(left, 64 << 10))
            med.append((ext, n))
            left -= n
    r.shuffle(med)
    counter: dict = {}
    for ext, n in med:
        k = counter[ext] = counter.get(ext, 0) + 1
        sub = f"projects/{TEAMS[k % len(TEAMS)]}/{2024 + k % 3}/{r.choice(_IDENT)}"
        name = f"{r.choice(_IDENT)}-{r.choice(_IDENT)}-{k:04d}"
        if ext in TEXT_EXT or ext == "json":
            items.append(("text", f"{sub}/{name}.{ext}", n, ext, 0o644))
        elif ext == "src":
            se = r.choice(("rs", "py", "c", "go", "java", "ts"))
            items.append(("src", f"{sub}/src/{name}.{se}", n, se, 0o644))
        elif ext in ("docx", "xlsx", "pptx", "pdf"):
            items.append((ext, f"{sub}/{name}.{ext}", n, None, 0o644))
        elif ext in ("png", "jpg"):
            items.append((ext, f"{sub}/images/{name}.{ext}", n, None, 0o644))
        elif ext in ("zip", "tar.gz", "tar.zst"):
            items.append(("archive", f"{sub}/archives/{name}.{ext}", n, ext, 0o644))
        elif ext == "sqlite":
            items.append(("sqlite", f"{sub}/db/{name}.sqlite", n, None, 0o644))
        elif ext == "parquet":
            items.append(("parquet", f"{sub}/parquet/{name}.parquet", n, None, 0o644))
        elif ext == "so":
            items.append(("so", f"{sub}/bin/lib{name}.so", n, None, 0o755))
        elif ext == "dat":
            items.append(("noise", f"{sub}/raw/{name}.dat", n, None, 0o600))
        elif ext == "img":
            items.append(("sparse", f"{sub}/images-vm/{name}.img", n,
                          sorted(((r.randrange(0, max(1, n - (1 << 20)))) & ~0xFFF, 64 << 10, "noise") for _ in range(4)), 0o644))
    # sparse: holes only, data at the end, scattered
    if not sparse_on:
        return items
    hs, ts, ss = (max(1 << 20, int(b * f)) for b in (256 << 20, 128 << 20, 512 << 20))
    items.append(("sparse", "sparse/holes-only.img", hs, [], 0o644))
    items.append(("sparse", "sparse/tail-only.img", ts, [(ts - 4096, 4096, "end")], 0o644))
    items.append(("sparse", "sparse/scattered.qcow2", ss, [((ss * k // 9) & ~0xFFF, 256 << 10, "noise") for k in range(8)], 0o644))
    return items


def exec_item(v: "Volume", it) -> int:
    op, rel, n, arg, mode = it
    r = random.Random(f"{v.seed}:{rel}")
    v.noise.r = r
    v.mt = r
    before = v.written
    if op == "text":
        v.text_file(rel, arg, n, r, mode)
    elif op == "src":
        v.src_file(rel, arg, n, r)
    elif op == "noise":
        v.write(rel, v.noise.chunks(n), mode)
    elif op == "empty":
        v.write(rel, b"", mode)
    elif op == "png":
        v.write(rel, v.png_bytes(n), mode)
    elif op == "jpg":
        b = v.jpg_bytes(n)
        v.write(rel if b else rel[:-4] + ".png", b or v.png_bytes(n), mode)
    elif op in ("docx", "xlsx", "pptx", "pdf"):
        v.write(rel, getattr(v, op)(n, r), mode)
    elif op == "archive":
        v.archive(v.root / rel, arg, n, r)
    elif op == "sqlite":
        v.sqlite(v.root / rel, n, r)
    elif op == "parquet":
        if not v.parquet(v.root / rel, n, r):
            v.text_file(rel[:-8] + ".csv", "csv", n, r)
    elif op == "so":
        hdr = b"\x7fELF\x02\x01\x01\x00" + bytes(8) + b"\x03\x00\x3e\x00\x01\x00\x00\x00"
        v.write(rel, [hdr, *v.noise.chunks(n)], mode)
    elif op == "xfs-image":
        mkfs = _shutil.which("mkfs.xfs")
        if mkfs:
            p = v.root / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            with open(p, "wb") as f:
                f.truncate(n)
            import uuid
            u = uuid.UUID(int=random.Random(f"{v.seed}:uuid:{rel}").getrandbits(128), version=4)
            _subprocess.run([mkfs, "-q", "-f", "-L", "demo-vm", "-m", f"uuid={u}", str(p)], check=True,
                            stdout=_subprocess.DEVNULL)
            if not _xfs_reproducible(p):
                v.notes.add("no xfs_db: the vm disk image carries mkfs's clock (the same seed gives another image)")
            v.written += n
            v._done(p, mode)
        else:
            v.notes.add("no mkfs.xfs: the vm disk image is sparse data, no filesystem")
            exec_item(v, ("sparse", rel, n, arg, mode))
    elif op == "sparse":
        ext = []
        for off, ln, kind in arg:
            data = (v.noise.take(ln) if kind == "noise" else b"END!" * (ln // 4) if kind == "end"
                    else v.pools.text("log", ln, r))
            ext.append((off, data))
        v.sparse(rel, n, ext, mode)
    else:
        raise ValueError(op)
    return v.written - before


_WORKER = None


def _worker_init(root: str, seed: int):
    global _WORKER
    _WORKER = Volume(pathlib.Path(root), seed)


def _worker_run(batch):
    n = sum(exec_item(_WORKER, it) for it in batch)
    return n, len(batch), sorted(_WORKER.notes)


def _xfs_reproducible(p: pathlib.Path) -> bool:
    """THE SAME SEED, THE SAME IMAGE: mkfs.xfs stamps every inode of the
    first chunk with the clock (atime, mtime, ctime, crtime) and a random
    generation number — two runs, or the trees of six workers against one,
    never matched. Those fields of the 64 inodes from the root on are set to
    0 (xfs_db rewrites each inode's CRC). False where xfs_db is not there."""
    xdb = _shutil.which("xfs_db")
    if not xdb:
        return False
    out = _subprocess.run([xdb, "-r", "-c", "sb 0", "-c", "p rootino", str(p)], capture_output=True, text=True)
    try:
        root = int(out.stdout.split("=")[1])
    except (IndexError, ValueError):
        return False
    args = [xdb, "-x"]
    for ino in range(root, root + 64):
        args += ["-c", f"inode {ino}", "-c", "write -d core.gen 0"]
        for t in ("core.atime", "core.mtime", "core.ctime", "v3.crtime"):
            args += ["-c", f"write -d {t}.sec 0", "-c", f"write -d {t}.nsec 0"]
    args.append(str(p))
    return _subprocess.run(args, stdout=_subprocess.DEVNULL, stderr=_subprocess.DEVNULL).returncode == 0


def build_volume(S: pathlib.Path, total: int, seed: int, small_files: int, jobs: int, say,
                 lay: "Layout" = None) -> dict:
    t0 = _time.time()
    lay = lay or Layout(small_files)
    # 1. the every-type tree — every shape a filesystem has
    if lay.w("every-type") > 0:
        build(S / "every-type", SCALES["demo"], seed)
    for dp, dn, fn in os.walk(S / "every-type"):  # its files' times from the seed too
        for n in fn:
            p = os.path.join(dp, n)
            if os.path.isfile(p) and not os.path.islink(p):
                t = EPOCH_2026 + random.Random(f"{seed}:mtime:{os.path.relpath(p, S)}").randrange(300 * 86400)
                os.utime(p, (t, t))
    # 2. the corpus, from its plan, by `jobs` workers (biggest first)
    nh = round(200 * lay.w("hardlink"))
    nsym = lay.w("symlink")
    if lay.files:
        # ABOUT N FILES: the small files are what is left once the fixed
        # sets (the every-type tree, the hard links' extra names) and the
        # medium and large files are counted — the medium count depends on
        # the small files' bytes, so the count settles in a few rounds
        fixed = sum(len(fn) for _, _, fn in os.walk(S / "every-type")) + nh
        n = max(2000, lay.files - fixed)
        for _ in range(4):
            lay.small_files = n
            items = plan_volume(total, seed, 0, lay=lay)
            others = len(items) - n
            nxt = max(100, lay.files - fixed - others)
            if nxt == n:
                break
            n = nxt
        lay.small_files = n
    items = plan_volume(total, seed, 0, lay=lay)
    order = sorted(range(len(items)), key=lambda i: -items[i][2] if items[i][2] >= (8 << 20) else 0)
    batches, cur = [], []
    for i in order:
        it = items[i]
        if it[2] >= (8 << 20):
            batches.append([it])
        else:
            cur.append(it)
            if len(cur) >= 256:
                batches.append(cur)
                cur = []
    if cur:
        batches.append(cur)
    planned = sum(it[2] for it in items)
    say(f"plan: {len(items)} files, {planned / GB:.2f} GB, {jobs} worker(s)")
    done = nfiles = 0
    notes: set = set()
    step = max(planned // 20, 1)
    mark = step
    import multiprocessing as mp
    with mp.get_context("fork").Pool(jobs, initializer=_worker_init, initargs=(str(S), seed)) as pool:
        for n, k, ns in pool.imap_unordered(_worker_run, batches):
            done += n
            nfiles += k
            notes.update(ns)
            if done >= mark:
                say(f"{done / GB:.1f} GB, {nfiles} files ({_time.time() - t0:.0f}s)")
                mark = done + step
    # 3. links: hard links and symlinks of every kind (on the written tree)
    files = sorted(str(p.relative_to(S)) for p in (S / "small/tree").rglob("*") if p.is_file())
    lr = random.Random(f"{seed}:links")
    for k, rel in enumerate(lr.sample(files, min(nh, len(files)))):
        q = S / f"links/hard/{k:03d}-{os.path.basename(rel)}"
        q.parent.mkdir(parents=True, exist_ok=True)
        os.link(S / rel, q)
    for k, rel in enumerate(lr.sample(files, min(round(500 * nsym), len(files)))):
        q = S / f"links/rel/{k:03d}-{os.path.basename(rel)}"
        q.parent.mkdir(parents=True, exist_ok=True)
        q.symlink_to(os.path.relpath(S / rel, q.parent))
    for a in range(0, 32 if nsym > 0 else 0, 2):
        q = S / f"links/dirs/tree-{a:02x}"
        q.parent.mkdir(parents=True, exist_ok=True)
        q.symlink_to(f"../../small/tree/{a:02x}")
    for k, rel in enumerate(lr.sample(files, min(round(10 * nsym), len(files)))):
        q = S / f"links/abs/{k:02d}-{os.path.basename(rel)}"
        q.parent.mkdir(parents=True, exist_ok=True)
        q.symlink_to((S / rel).resolve())
    for k in range(round(10 * nsym)):
        q = S / f"links/dangling/gone-{k:02d}"
        q.parent.mkdir(parents=True, exist_ok=True)
        q.symlink_to(f"../nowhere/missing-{k:02d}.txt")
    if lay.w("empty") > 0:
        (S / "empty-dirs/a/b/c").mkdir(parents=True, exist_ok=True)
        (S / "empty-dirs/d").mkdir(parents=True, exist_ok=True)
    os.chmod(S / "small/tree/00", 0o750)
    os.chmod(S / "small/wide", 0o2775)
    # 4. the directories' times, fixed: a tree written twice reads the same
    for dp in sorted((w[0] for w in os.walk(S)), key=lambda d: -d.count(os.sep)):
        t = EPOCH_2026 + random.Random(f"{seed}:dir:{os.path.relpath(dp, S)}").randrange(300 * 86400)
        os.utime(dp, (t, t))
    say(f"written: {done / GB:.2f} GB in {_time.time() - t0:.0f}s")
    return {"notes": sorted(notes), "generate_secs": round(_time.time() - t0, 1), "jobs": jobs,
            **({"small_files_drawn": lay.small_files} if lay.files else {})}


def tree_stats(S: pathlib.Path, full: bool = True) -> dict:
    """What the tree holds: entries by kind, bytes apparent and allocated,
    the type mix (count and bytes per extension)."""
    st = dict(files=0, dirs=0, symlinks=0, dangling=0, hardlinked=0, special=0, sparse=0, empty=0,
              bytes=0, allocated=0, max_depth=0, longest_name=0)
    mix: dict = {}
    stack = [(str(S), 0)]
    while stack:
        d, depth = stack.pop()
        st["max_depth"] = max(st["max_depth"], depth)
        # a change step running beside this one may rename or delete what
        # the walk is about to read: what is gone is not counted (the last
        # step to finish counts again, after every other one is done)
        try:
            it = os.scandir(d)
        except FileNotFoundError:
            continue
        with it:
            for e in it:
                st["longest_name"] = max(st["longest_name"], len(e.name.encode()))
                if e.is_symlink():
                    st["symlinks"] += 1
                    if full and not os.path.exists(e.path):
                        st["dangling"] += 1
                    continue
                if e.is_dir():
                    st["dirs"] += 1
                    stack.append((e.path, depth + 1))
                    continue
                try:
                    s = e.stat(follow_symlinks=False)
                except FileNotFoundError:
                    continue
                if not _stat.S_ISREG(s.st_mode):
                    st["special"] += 1
                    continue
                st["files"] += 1
                st["bytes"] += s.st_size
                st["allocated"] += s.st_blocks * 512
                if full:
                    if s.st_nlink > 1:
                        st["hardlinked"] += 1
                    if s.st_size == 0:
                        st["empty"] += 1
                    elif s.st_blocks * 512 < s.st_size // 2:
                        st["sparse"] += 1
                    n = e.name.lower()
                    if n.endswith((".tar.gz", ".tar.zst")):
                        ext = ".".join(n.split(".")[-2:])
                    elif "." in n.lstrip("."):
                        ext = n.rsplit(".", 1)[1]
                    else:
                        ext = "(none)"
                    m = mix.setdefault(ext.lower()[:12], [0, 0])
                    m[0] += 1
                    m[1] += s.st_size
    if full:
        st["mix"] = {k: {"files": c, "bytes": b} for k, (c, b) in sorted(mix.items(), key=lambda kv: -kv[1][1])}
    return st


def _writable(p) -> None:
    """an edit is the owner's: a 444 file is made writable first (that is a mode change too)"""
    m = os.stat(p).st_mode
    if not m & 0o200:
        os.chmod(p, _stat.S_IMODE(m) | 0o200)


def _manifest_path(S: pathlib.Path, given) -> pathlib.Path:
    return pathlib.Path(given) if given else S.parent / (S.name + ".manifest.json")


def _undo_dir(mp: pathlib.Path) -> pathlib.Path:
    """the change sets' undo journal and the base index, beside the manifest"""
    return mp.with_name(mp.name[: -len(".manifest.json")] + ".undo" if mp.name.endswith(".manifest.json") else mp.name + ".undo")


def volume_params(total: int, seed: int, small_files: int, lay: "Layout" = None) -> dict:
    # the layout knobs only when given: a tree made without them keeps the
    # manifest it always had (its --check still passes)
    return {"generator": "ao-make-testdata", "volume_version": VOLUME_VERSION, "size": total, "seed": seed,
            "small_files": small_files, **(lay.params() if lay else {})}


# ── THE INDEX: what a crawl diff compares ───────────────────────────
# One entry per path below the root (the root itself is not an entry):
# its type, and what a change shows in — a file's size, mode and mtime,
# a directory's mode and mtime (its size is the filesystem's business),
# a symlink's target. Saved for the BASE state; the delta a pack must
# find is the current tree compared with it.
def tree_index(S: pathlib.Path) -> dict:
    idx = {}
    root = str(S)
    stack = [root]
    while stack:
        d = stack.pop()
        with os.scandir(d) as it:
            for e in it:
                rel = e.path[len(root) + 1:]
                s = e.stat(follow_symlinks=False)
                if _stat.S_ISLNK(s.st_mode):
                    idx[rel] = ("l", 0, 0, 0, os.readlink(e.path))
                elif _stat.S_ISDIR(s.st_mode):
                    idx[rel] = ("d", 0, _stat.S_IMODE(s.st_mode), s.st_mtime_ns, "")
                    stack.append(e.path)
                elif _stat.S_ISREG(s.st_mode):
                    idx[rel] = ("f", s.st_size, _stat.S_IMODE(s.st_mode), s.st_mtime_ns, "")
                else:
                    idx[rel] = ("o", 0, _stat.S_IMODE(s.st_mode), s.st_mtime_ns, "")
    return idx


def save_index(idx: dict, p: pathlib.Path) -> None:
    p.parent.mkdir(parents=True, exist_ok=True)
    with open(p, "w") as f:
        for k in sorted(idx):
            f.write(_json.dumps([k, *idx[k]], ensure_ascii=False) + "\n")


def load_index(p: pathlib.Path) -> dict:
    idx = {}
    with open(p) as f:
        for line in f:
            k, *v = _json.loads(line)
            idx[k] = tuple(v)
    return idx


def compare_index(base: dict, cur: dict) -> dict:
    # a fifo or a device is no entry of a crawl: a pack does not carry it
    base = {k: v for k, v in base.items() if v[0] != "o"}
    cur = {k: v for k, v in cur.items() if v[0] != "o"}
    added = [k for k in cur if k not in base]
    deleted = [k for k in base if k not in cur]
    changed = [k for k in cur if k in base and cur[k] != base[k]]
    kind = lambda ks, t: sum(1 for k in ks if (cur.get(k) or base.get(k))[0] == t)
    return {
        "added": len(added), "changed": len(changed), "deleted": len(deleted),
        "unchanged": len(cur) - len(added) - len(changed),
        "added_files": kind(added, "f"), "added_dirs": kind(added, "d"), "added_symlinks": kind(added, "l"),
        "changed_files": kind(changed, "f"), "changed_dirs": kind(changed, "d"), "changed_symlinks": kind(changed, "l"),
        "deleted_files": kind(deleted, "f"), "deleted_dirs": kind(deleted, "d"), "deleted_symlinks": kind(deleted, "l"),
        "bytes_added": sum(cur[k][1] for k in added), "bytes_changed": sum(cur[k][1] for k in changed),
        "bytes_deleted": sum(base[k][1] for k in deleted),
    }


# ── THE CHANGE STEPS: a delta in five recorded parts ────────────────
# modify · add · delete · rename · attrs — each a separate invocation (a
# separate step of a scenario), each deterministic for the base tree and
# the rounds before it, each journalled so `--reset` puts the base back
# byte for byte, mode for mode, time for time. A step already applied
# reports what it did and changes nothing more (a re-run is idempotent);
# a step that died half way undoes its own journal first and runs anew.
#
# ORDER-INDEPENDENT (user 2026-10-29: "these can be run in parallel"): a
# step draws its paths from the BASE index (never from the live tree,
# which the other steps of its round are changing) and only among the
# paths it OWNS — every base path belongs to exactly one of modify,
# delete, rename and attrs by a fixed partition of path and seed (`owner`;
# add writes a new directory and owns none). Paths an earlier round
# touched are left out (their journals are complete when a later round
# runs). Each step writes its own journal, so no two steps of a round
# write one file but the manifest, and that under a lock.
CHANGE_STEPS = ("modify", "add", "delete", "rename", "attrs")

# the shares of the partition, in percent (modify grows ~1.5 % of the data
# out of the medium text files, the others need fewer paths)
OWNERS = (("modify", 40), ("delete", 20), ("rename", 20), ("attrs", 20))


def owner_key(rel: str) -> str:
    """what a path is owned through: a leaf directory of the fan-out tree
    (small/tree/<a>/<b>/<c>) for itself and everything below it — rename
    moves such a leaf whole, so no other step may touch a file in it —
    any other path for itself"""
    parts = rel.split("/")
    if len(parts) >= 5 and parts[0] == "small" and parts[1] == "tree":
        return "/".join(parts[:5])
    return rel


def owner(seed: int, rel: str) -> str:
    """the ONE change step a base path belongs to: fixed by the path and
    the seed, the same in every round and every order"""
    h = int.from_bytes(_hashlib.blake2b(f"{seed}:{owner_key(rel)}".encode(), digest_size=8).digest(), "big") % 100
    acc = 0
    for step, share in OWNERS:
        acc += share
        if h < acc:
            return step
    return OWNERS[-1][0]


def _journal_name(step: str, rnd: int) -> str:
    return f"journal-{step}.jsonl" if rnd == 1 else f"journal-{step}-{rnd}.jsonl"


def _journals(undo: pathlib.Path) -> list:
    """every journal under undo, NEWEST FIRST: the later rounds before the
    earlier ones (a later round may change what an earlier one wrote: the
    add directory, a renamed file); within a round the steps own disjoint
    paths, in the reverse of CHANGE_STEPS for a fixed order; the one
    journal of a tree changed before the steps had their own (`journal.jsonl`)
    last. Each as (round, step, path)."""
    out = []
    for jp in undo.glob("journal-*.jsonl"):
        m = re.fullmatch(r"journal-([a-z]+)(?:-(\d+))?\.jsonl", jp.name)
        if m and m.group(1) in CHANGE_STEPS:
            out.append((int(m.group(2) or 1), m.group(1), jp))
    out.sort(key=lambda t: (-t[0], -CHANGE_STEPS.index(t[1])))
    legacy = undo / "journal.jsonl"
    if legacy.exists():
        out.append((0, "", legacy))
    return out


def _read_ops(jp: pathlib.Path) -> list:
    ops = []
    for line in jp.read_text().splitlines():
        try:
            ops.append(_json.loads(line))
        except ValueError:  # a line a dead step left half written
            break
    return ops


class Journal:
    """ONE step's journal (of one round): its undo records and the backups
    of the files it changed, apart from every other step's"""
    def __init__(self, undo: pathlib.Path, step: str, rnd: int = 1):
        self.undo = undo
        tag = step if rnd == 1 else f"{step}-{rnd}"
        self.files = undo / "files" / tag
        self.path = undo / _journal_name(step, rnd)
        self.files.mkdir(parents=True, exist_ok=True)
        self.seen = set()
        self.n = 0
        if self.path.exists():
            for op in _read_ops(self.path):
                self.n += 1
                self.seen.update(op[k] for k in ("path", "from", "to") if k in op)

    def add(self, op: dict) -> None:
        self.n += 1
        with open(self.path, "a") as f:
            f.write(_json.dumps(op, ensure_ascii=False) + "\n")
            f.flush()
            os.fsync(f.fileno())
        self.seen.update(op[k] for k in ("path", "from", "to") if k in op)

    def backup(self, S: pathlib.Path, rel: str) -> None:
        b = f"{self.files.relative_to(self.undo)}/{self.n:07d}"
        _shutil.copy2(S / rel, self.undo / b, follow_symlinks=False)
        self.add({"op": "restore", "path": rel, "backup": b})


class Touched:
    """the paths the journals of the EARLIER rounds name, and every
    directory above them: what a later round leaves alone"""
    def __init__(self, undo: pathlib.Path, rnd: int):
        self.paths, self.dirs = set(), set()
        for r, _, jp in _journals(undo):
            if r < rnd:  # the legacy journal (0) too
                for op in _read_ops(jp):
                    for k in ("path", "from", "to"):
                        if k in op:
                            self.paths.add(op[k])
                            parts = op[k].split("/")
                            self.dirs.update("/".join(parts[:i]) for i in range(1, len(parts)))

    def touched(self, rel: str) -> bool:
        """this path, or a directory above it, an earlier round's"""
        if rel in self.paths:
            return True
        parts = rel.split("/")
        return any("/".join(parts[:i]) in self.paths for i in range(1, len(parts)))

    def below(self, d: str) -> bool:
        """an earlier round touched something below this directory"""
        return d in self.dirs


def _undo_ops(S: pathlib.Path, undo: pathlib.Path, ops: list, tolerant: bool = False) -> tuple:
    """undo one journal's records, newest first. `tolerant` (adopt): a
    record whose path is no longer there is left as it is. (undone, left)"""
    undone = left = 0
    for op in reversed(ops):
        o = op["op"]
        p = S / op.get("path", op.get("from", ""))
        if o == "restore":
            if tolerant and not (p.is_symlink() or p.exists()):
                left += 1
                continue
            if p.is_symlink() or p.exists():
                p.unlink()
            p.parent.mkdir(parents=True, exist_ok=True)
            _shutil.copy2(undo / op["backup"], p, follow_symlinks=False)
        elif o == "symlink":
            if tolerant and not p.is_symlink():
                left += 1
                continue
            if p.is_symlink() or p.exists():
                p.unlink()
            p.symlink_to(op["target"])
        elif o == "remove":
            if p.exists():
                _shutil.rmtree(p)
        elif o == "rename":
            if (S / op["from"]).exists():
                os.rename(S / op["from"], S / op["to"])
            elif tolerant:
                left += 1
                continue
        elif o == "chmod":
            if p.exists():
                os.chmod(p, op["mode"])
        elif o == "utime":
            if p.exists():
                os.utime(p, ns=(op["atime_ns"], op["mtime_ns"]))
        undone += 1
    return undone, left


def change_step(S: pathlib.Path, step: str, man: dict, undo: pathlib.Path, rnd: int = 1) -> dict:
    seed = man["params"]["seed"]
    total = man["params"]["size"]
    # round 1 draws as it always did; a later round draws anew
    r = random.Random(f"{seed}:change:{step}" if rnd == 1 else f"{seed}:change:{step}:{rnd}")
    jp = undo / _journal_name(step, rnd)
    if jp.exists():
        # THIS step died half way before (no record in the manifest): its
        # own journal undone, so it starts from where it started
        _undo_ops(S, undo, _read_ops(jp))
        jp.unlink()
        _shutil.rmtree(undo / "files" / (step if rnd == 1 else f"{step}-{rnd}"), ignore_errors=True)
    j = Journal(undo, step, rnd)
    prior = Touched(undo, rnd)
    # after every base mtime, fixed — a later round a week later each
    now = EPOCH_2026 + 330 * 86400 + (rnd - 1) * 7 * 86400 + CHANGE_STEPS.index(step) * 3600
    # WHAT THE STEP DRAWS FROM: the base index — fixed, whatever the other
    # steps of the round have done so far — its own share of it, less what
    # an earlier round touched. The counts that size a step are the whole
    # base's, so a share draws as much as the whole tree did.
    base = load_index(undo / "base.index")
    all_files = [k for k, v in base.items() if v[0] == "f"]
    is_small = lambda p: p.startswith(("small/tree/", "small/wide/"))
    n_files = len(all_files)
    n_small = sum(1 for p in all_files if is_small(p))
    files = []
    for p in all_files:
        if owner(seed, p) != step or prior.touched(p):
            continue
        try:
            s = os.lstat(S / p)
        except FileNotFoundError:
            continue
        if _stat.S_ISREG(s.st_mode) and s.st_nlink == 1:
            files.append((p, s.st_size))
    medium = [(p, n) for p, n in files if p.startswith("projects/") and not p.endswith(".img")]
    small = [(p, n) for p, n in files if is_small(p)]
    rep = {"step": step}
    if step == "modify":
        # medium text files grow by a block (~1.5 % of the data), 1 % of the
        # small editable ones by a line, five symlinks are retargeted
        v = Volume(S, seed)
        target = int(total * 0.015)
        texts = [(p, n) for p, n in medium if p.endswith((".csv", ".log", ".jsonl", ".sql", ".tsv", ".md", ".txt"))]
        r.shuffle(texts)
        grown = before = 0
        nf = 0
        for p, n in texts:  # files of ~1.5 % of the data, each grown by a twentieth
            if before >= target:
                break
            if n > target - before + (16 << 20):
                continue
            j.backup(S, p)
            _writable(S / p)
            v.noise.r = v.mt = rr = random.Random(f"{seed}:modify:{p}")
            with open(S / p, "ab") as f:
                for ch in v.pools.chunks(TEXT_EXT[p.rsplit(".", 1)[1]], max(4096, n // 20), rr):
                    f.write(ch)
            os.utime(S / p, (now, now))
            before += n
            grown += os.path.getsize(S / p) - n
            nf += 1
        editable = [(p, n) for p, n in small if p.endswith((".rs", ".py", ".c", ".h", ".go", ".java", ".js", ".ts", ".sh",
                                                            ".toml", ".md", ".txt", ".log", ".csv"))]
        for p, n in r.sample(editable, min(len(editable), max(1, n_small // 100))):
            j.backup(S, p)
            _writable(S / p)
            line = f"\n# edited by the change set's modify step\n".encode() + b"x" * r.randint(1, 512)
            with open(S / p, "ab") as f:
                f.write(line)
            os.utime(S / p, (now, now))
            before += n
            grown += len(line)
            nf += 1
        # the relative symlinks are modify's alone (no other step touches a
        # symlink); one an earlier round retargeted would show no change
        links = sorted(k.rsplit("/", 1)[1] for k, v_ in base.items()
                       if v_[0] == "l" and k.startswith("links/rel/") and k.count("/") == 2 and not prior.touched(k))
        for name in r.sample(links, min(5, len(links))):
            rel = f"links/rel/{name}"
            j.add({"op": "symlink", "path": rel, "target": os.readlink(S / rel)})
            (S / rel).unlink()
            (S / rel).symlink_to("../../every-type/inventory.csv")
        rep.update(files=nf, symlinks=min(5, len(links)), bytes_before=before, bytes_after=before + grown, bytes_grown=grown)
    elif step == "add":
        # a new project drop of mixed kinds (~1 % of the data) and new small files
        top = "changes" if rnd == 1 else f"changes-{rnd}"
        if (S / top).exists():
            raise SystemExit(f"error: {S / top} exists already — reset the tree first")
        j.add({"op": "remove", "path": top})
        v = Volume(S, seed + 1)
        items, k, planned, target = [], 0, 0, int(total * 0.01)
        kinds = ("csv", "log", "jsonl", "xml", "docx", "pdf", "png", "zip", "sqlite")
        while planned < target:
            kind = kinds[k % len(kinds)]
            n = min(_log_uniform(r, 256 << 10, 64 << 20), target - planned + (64 << 10))
            rel = f"{top}/added/{kind}/{r.choice(_IDENT)}-{k:04d}.{kind}"
            op = ("text" if kind in TEXT_EXT else "archive" if kind == "zip" else kind)
            items.append((op, rel, n, kind if op in ("text", "archive") else None, 0o644))
            planned += n
            k += 1
        for i in range(max(10, n_small // 200)):
            ext = r.choice(("rs", "py", "md", "json", "yaml"))
            rel = f"{top}/added/small/{i % 7}/{r.choice(_IDENT)}-{i:05d}.{ext}"
            items.append(("src" if ext in SRC_EXT else "text", rel, r.randint(64, 16 << 10), ext, 0o644))
        nbytes = sum(exec_item(v, it) for it in items)
        for dp, dn, fn in os.walk(S / top):
            for n in fn:
                os.utime(os.path.join(dp, n), (now, now))
        ndirs = sum(1 for _ in (S / top).rglob("*") if _.is_dir()) + 1
        for dp, dn, fn in os.walk(S / top, topdown=False):
            os.utime(dp, (now, now))
        rep.update(files=len(items), dirs=ndirs, bytes=nbytes)
    elif step == "delete":
        # 1 % of the small files, two medium ones
        pick = r.sample(small, min(len(small), max(1, n_small // 100))) + r.sample(medium, min(2, len(medium)))
        nbytes = 0
        for p, n in pick:
            j.backup(S, p)
            os.unlink(S / p)
            nbytes += n
        rep.update(files=len(pick), bytes=nbytes)
    elif step == "rename":
        # one leaf directory of the fan-out tree and five medium files move
        leaves = sorted(k for k, v_ in base.items()
                        if v_[0] == "d" and k.startswith("small/tree/") and k.count("/") == 4
                        and owner(seed, k) == step and not prior.touched(k) and not prior.below(k)
                        and (S / k).is_dir())
        moved_files = moved_bytes = 0
        ndirs = 0
        if leaves:
            d = r.choice(leaves)
            new = f"{os.path.dirname(d)}/renamed-{os.path.basename(d)}"
            for q in sorted((S / d).rglob("*")):
                if q.is_file() and not q.is_symlink():
                    moved_files += 1
                    moved_bytes += q.stat().st_size
            j.add({"op": "rename", "from": new, "to": d})
            os.rename(S / d, S / new)
            ndirs = 1
        nf = 0
        for p, n in r.sample(medium, min(5, len(medium))):
            new = f"{os.path.dirname(p)}/renamed-{os.path.basename(p)}"
            j.add({"op": "rename", "from": new, "to": p})
            os.rename(S / p, S / new)
            nf += 1
            moved_bytes += n
        rep.update(dirs=ndirs, files_in_dirs=moved_files, files=nf, bytes=moved_bytes)
    elif step == "attrs":
        # 0.5 % of the files get another mode, 20 small files a later mtime
        nm = 0
        modable = [(p, n) for p, n in files if n < (64 << 20)]  # a mode change is a changed file a delta carries
        for p, n in r.sample(modable, min(len(modable), max(1, n_files // 200))):
            m = _stat.S_IMODE(os.lstat(S / p).st_mode)
            new = r.choice([x for x in (0o600, 0o640, 0o444, 0o755) if x != m])
            j.add({"op": "chmod", "path": p, "mode": m})
            os.chmod(S / p, new)
            nm += 1
        rest = [(p, n) for p, n in small if p not in j.seen]
        nt = 0
        for p, n in r.sample(rest, min(20, len(rest))):
            s = os.lstat(S / p)
            j.add({"op": "utime", "path": p, "atime_ns": s.st_atime_ns, "mtime_ns": s.st_mtime_ns})
            os.utime(S / p, ns=(s.st_atime_ns, s.st_mtime_ns + 86400 * 10**9))
            nt += 1
        rep.update(modes=nm, touched=nt, bytes=0)
    if rnd > 1:
        rep["round"] = rnd
    rep["at"] = _time.strftime("%Y-%m-%dT%H:%M:%SZ", _time.gmtime())
    return rep


def _applied_order(c: dict) -> tuple:
    """the manifest lists the applied steps by round, then in CHANGE_STEPS
    order — whatever order they finished in"""
    return (c.get("round", 1), CHANGE_STEPS.index(c["step"]) if c["step"] in CHANGE_STEPS else 99)


class ManifestLock:
    """the steps of a round running at once share ONE file, the manifest:
    every read-change-write of it holds this lock (`<dir>.undo/lock`)"""
    def __init__(self, undo: pathlib.Path):
        undo.mkdir(parents=True, exist_ok=True)
        self.path = undo / "lock"

    def __enter__(self):
        self.f = open(self.path, "a")
        _fcntl.flock(self.f.fileno(), _fcntl.LOCK_EX)
        return self

    def __exit__(self, *exc):
        _fcntl.flock(self.f.fileno(), _fcntl.LOCK_UN)
        self.f.close()


def save_manifest(mp: pathlib.Path, man: dict) -> None:
    """atomically (a step reading it beside a step writing it never sees half)"""
    tmp = mp.with_name(f".{mp.name}.{os.getpid()}.tmp")
    tmp.write_text(_json.dumps(man, indent=1, ensure_ascii=False) + "\n")
    os.replace(tmp, mp)


def reset_tree(S: pathlib.Path, man: dict, undo: pathlib.Path) -> int:
    """undo every journalled change — every step's journal, the later
    rounds first — then the directories' times and modes from the base
    index: the tree is the base again"""
    for m in undo.glob("mark-*.index"):  # a mark is a state the reset leaves
        m.unlink()
    man.pop("marks", None)
    n = 0
    for _, _, jp in _journals(undo):
        ops = _read_ops(jp)
        _undo_ops(S, undo, ops)
        n += len(ops)
    base = load_index(undo / "base.index")
    for rel, (t, size, mode, mtime, _) in sorted(base.items(), key=lambda kv: -kv[0].count("/")):
        if t == "d" and (S / rel).is_dir():
            os.chmod(S / rel, mode)
            os.utime(S / rel, ns=(mtime, mtime))
    for _, _, jp in _journals(undo):
        jp.unlink()
    _shutil.rmtree(undo / "files", ignore_errors=True)
    return n


def adopt_tree(S: pathlib.Path, mp: pathlib.Path, undo: pathlib.Path, params: dict, say) -> dict:
    """TAKE AN EXISTING TREE AS THE ONE THESE PARAMETERS DESCRIBE (2026-10-28:
    the 20 GB demo-1 was trimmed to 5 GB by hand; a demo's --keep must reuse
    it, not regenerate it). The change steps its journal records are undone
    where they still can be — a journalled file that is no longer there (the
    trim took it) stays gone — then the tree AS IT IS becomes the base: a new
    base index, no change steps applied, a manifest with these parameters
    (and a record of the adoption). The tree is not regenerated: its bytes
    are what they are, so the same parameters on an empty target would
    write another tree."""
    if not S.is_dir():
        raise SystemExit(f"error: --adopt: {S} is no tree to adopt")
    old = _json.loads(mp.read_text()) if mp.is_file() else {}
    undone = kept_gone = 0
    for _, _, jp in _journals(undo) if undo.is_dir() else []:
        u, k = _undo_ops(S, undo, _read_ops(jp), tolerant=True)
        undone += u
        kept_gone += k
        jp.unlink()
    _shutil.rmtree(undo / "files", ignore_errors=True)
    say(f"adopt: {undone} journalled change(s) undone, {kept_gone} on paths no longer there left as they are")
    save_index(tree_index(S), undo / "base.index")
    stats = tree_stats(S)
    man = {"params": params, "built_at": old.get("built_at"),
           "adopted": {"at": _time.strftime("%Y-%m-%dT%H:%M:%SZ", _time.gmtime()), "from_params": old.get("params"),
                       "undone": undone, "left": kept_gone},
           "notes": old.get("notes", []), "base": stats, "current": stats, "applied": []}
    save_manifest(mp, man)
    return stats


def _layout(a) -> "Layout":
    """the layout knobs of the command line (not given = the default draw)"""
    given = lambda v: v not in (None, "", "0")
    sm = parse_size(a.small_max) if given(a.small_max) else 0
    mm = parse_size(a.medium_max) if given(a.medium_max) else 0
    if sm and sm <= 48:
        raise SystemExit("error: --small-max must be more than 48 bytes")
    if mm and mm <= (256 << 10):
        raise SystemExit("error: --medium-max must be more than 256KB (a medium file is 256 KB at least)")
    if a.depth and not 1 <= a.depth <= 400:
        raise SystemExit("error: --depth is 1 … 400 (the deep chain's levels)")
    if a.files and a.small_files:
        raise SystemExit("error: --files and --small-files both count files — give one")
    return Layout(a.small_files, sm, mm, a.files, a.mix or "", a.size_distribution or "", a.depth)


def _free_gb(p: pathlib.Path) -> int:
    while not p.exists():
        p = p.parent
    st = os.statvfs(p)
    return st.f_bavail * st.f_frsize // (1 << 30)


def volume_main(a) -> int:
    S = pathlib.Path(a.dir)
    mp = _manifest_path(S, a.manifest)
    undo = _undo_dir(mp)
    say = lambda m: print(f"{S}: {m}", file=sys.stderr, flush=True)
    save = lambda man: save_manifest(mp, man)
    if a.check or a.change or a.reset or a.change_report or a.mark:
        if not mp.is_file():
            print(f"{S}: no manifest at {mp} — generate the tree with --size first", file=sys.stderr)
            return 1
        man = _json.loads(mp.read_text())
    if a.check:
        if a.size is not None:
            want = volume_params(parse_size(a.size), a.seed, a.small_files, _layout(a))
            if man.get("params") != want:
                print(f"{S}: the manifest was made with other parameters: {man.get('params')} ≠ {want}", file=sys.stderr)
                return 1
        if not S.is_dir() or not (undo / "base.index").is_file():
            print(f"{S}: the tree or its base index is not there", file=sys.stderr)
            return 1
        now = tree_stats(S, full=False)
        cur = man.get("current", {})
        for k in ("files", "dirs", "symlinks", "bytes"):
            if now[k] != cur.get(k):
                print(f"{S}: {k} {now[k]} ≠ the manifest's {cur.get(k)} — the tree is not the one it describes", file=sys.stderr)
                return 1
        print(f"{S}: matches its manifest ({cur['files']} files, {cur['bytes'] / GB:.2f} GB; "
              f"change steps applied: {', '.join(c['step'] for c in man.get('applied', [])) or 'none'})")
        return 0
    if a.reset:
        n = reset_tree(S, man, undo)
        cmp = compare_index(load_index(undo / "base.index"), tree_index(S))
        man["applied"] = []
        man["current"] = tree_stats(S)
        save(man)
        if cmp["added"] or cmp["changed"] or cmp["deleted"]:
            print(f"{S}: reset left differences from the base: {_json.dumps(cmp)}", file=sys.stderr)
            return 1
        print(_json.dumps({"reset": True, "undone": n, "entries": cmp["unchanged"],
                           "files": man["current"]["files"], "bytes": man["current"]["bytes"]}))
        return 0
    if a.mark:
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", a.mark):
            raise SystemExit(f"error: --mark {a.mark!r}: a name of letters, digits, '.', '_', '-'")
        idx = tree_index(S)
        save_index(idx, undo / f"mark-{a.mark}.index")
        with ManifestLock(undo):
            man = _json.loads(mp.read_text())
            man.setdefault("marks", {})[a.mark] = {"at": _time.strftime("%Y-%m-%dT%H:%M:%SZ", _time.gmtime()),
                                                   "after": [c["step"] + (f"@{c['round']}" if c.get("round") else "")
                                                             for c in man.get("applied", [])], "entries": len(idx)}
            save(man)
        print(_json.dumps({"mark": a.mark, **man["marks"][a.mark]}, ensure_ascii=False))
        return 0
    if a.change_report:
        ref = undo / (f"mark-{a.since}.index" if a.since else "base.index")
        if not ref.is_file():
            print(f"{S}: no mark {a.since!r} (set it with --mark {a.since})" if a.since else f"{S}: no base index", file=sys.stderr)
            return 1
        cmp = compare_index(load_index(ref), tree_index(S))
        if a.since:
            cmp["since"] = a.since
        cmp["steps"] = man.get("applied", [])
        print(_json.dumps(cmp, ensure_ascii=False))
        return 0
    if a.change:
        if a.change not in CHANGE_STEPS:
            raise SystemExit(f"error: --change must be one of {', '.join(CHANGE_STEPS)}")
        if a.round < 1:
            raise SystemExit("error: --round must be 1 or more")
        done = [c for c in man.get("applied", []) if c["step"] == a.change and c.get("round", 1) == a.round]
        if done:
            print(_json.dumps({**done[0], "already_applied": True}, ensure_ascii=False))
            return 0
        rep = change_step(S, a.change, man, undo, a.round)
        # THE MANIFEST UNDER THE LOCK: read anew (a step beside this one may
        # have recorded itself meanwhile), this step added, the tree's
        # statistics taken now — the last step of a round to get here takes
        # them after every other one is done, so they are the tree's
        with ManifestLock(undo):
            man = _json.loads(mp.read_text())
            man["applied"] = sorted([c for c in man.get("applied", [])
                                     if not (c["step"] == a.change and c.get("round", 1) == a.round)] + [rep],
                                    key=_applied_order)
            man["current"] = tree_stats(S)
            save(man)
        say(", ".join(f"{k} {v}" for k, v in rep.items() if k not in ("step", "at")))
        print(_json.dumps(rep, ensure_ascii=False))
        return 0
    total = parse_size(a.size)
    _layout(a)  # a wrong knob refuses before anything is touched
    if a.adopt:
        stats = adopt_tree(S, mp, undo, volume_params(total, a.seed, a.small_files, _layout(a)), say)
        print(f"{S}: adopted as --size {a.size} --seed {a.seed}: {stats['files']} files, "
              f"{stats['bytes'] / GB:.2f} GB apparent — manifest {mp}")
        return 0
    if a.keep and mp.is_file() and S.is_dir():
        a.check = True
        if volume_main(a) == 0:
            return 0
        a.check = False
        say("not the tree these parameters make — generating it anew")
    if a.need_free_gb:
        need = a.need_free_gb + -(-total // (1 << 30))
        free = _free_gb(S if S.exists() else S.parent)
        if free < need:
            print(f"{S}: refused — {free} GB free, generating {a.size} needs {need} "
                  f"({a.need_free_gb} GB stay free beside the tree)", file=sys.stderr)
            return 3
    if (a.clean or a.keep) and S.exists():
        _shutil.rmtree(S)
    for p in (mp,):
        if p.exists():
            p.unlink()
    _shutil.rmtree(undo, ignore_errors=True)
    S.mkdir(parents=True, exist_ok=True)
    lay = _layout(a)
    info = build_volume(S, total, a.seed, a.small_files, a.jobs or min(8, os.cpu_count() or 1), say, lay)
    stats = tree_stats(S)
    save_index(tree_index(S), undo / "base.index")
    man = {"params": volume_params(total, a.seed, a.small_files, _layout(a)), "built_at": _time.strftime("%Y-%m-%dT%H:%M:%SZ", _time.gmtime()),
           **info, "base": stats, "current": stats, "applied": []}
    save(man)
    print(f"{S}: {stats['files']} files, {stats['dirs']} dirs, {stats['symlinks']} symlinks ({stats['dangling']} dangling), "
          f"{stats['hardlinked']} hard-linked, {stats['sparse']} sparse, {stats['empty']} empty, "
          f"{stats['bytes'] / GB:.2f} GB apparent / {stats['allocated'] / GB:.2f} GB allocated, "
          f"depth {stats['max_depth']}, {len(stats['mix'])} extensions — manifest {mp}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(
        prog="ao-make-testdata",
        usage=("ao-make-testdata <dir> [--scale tiny|small|demo|big] [--seed N] [--clean]\n"
               "       ao-make-testdata <dir> --size 20GB [--files N | --small-files N] [--small-max SIZE] [--medium-max SIZE]\n"
               "                        [--mix KIND=W,…] [--size-distribution small=S,medium=M,large=L] [--depth N]\n"
               "                        [--seed N] [--clean | --keep | --adopt] [--need-free-gb N] [--manifest F]\n"
               "       ao-make-testdata <dir> --check [--size 20GB --seed N …] | --reset | --change STEP | --change-report"),
        description="create a test source tree with shape and variety",
    )
    ap.add_argument("dir", help="where the tree is written")
    ap.add_argument("--scale", default="demo", choices=sorted(SCALES),
                    help="how much of it (default: demo)")
    ap.add_argument("--seed", type=int, default=20260902,
                    help="deterministic for a given scale + seed")
    ap.add_argument("--clean", action="store_true", help="empty the directory first")
    ap.add_argument("--step", type=int, metavar="N",
                    help="apply edit step N (1..10) to the existing tree instead of building it")
    ap.add_argument("--steps", action="store_true", help="list the edit steps and exit")
    ap.add_argument("--size", metavar="SIZE",
                    help="a VOLUME tree of this size (20GB, 500MB, 2GiB): the every-type tree plus a corpus of "
                         "many file types and sizes, with a manifest beside it")
    ap.add_argument("--small-files", type=int, default=0, metavar="N",
                    help="with --size: how many small files (default: 220000 per 20 GB, at least 2000)")
    ap.add_argument("--small-max", metavar="SIZE", default="0",
                    help="with --size: the largest a small file is drawn (16KB, 4KB; default 32KB) — "
                         "smaller small files leave room for more of them")
    ap.add_argument("--medium-max", metavar="SIZE", default="0",
                    help="with --size: the largest a medium file is drawn (4MB, 32MB; default 192MB) — "
                         "the medium budget becomes more files of every kind")
    ap.add_argument("--files", type=int, default=0, metavar="N",
                    help="with --size: about N files in all (the small files are what the rest leaves); "
                         "instead of --small-files")
    ap.add_argument("--mix", metavar="KIND=W,…", default="",
                    help="with --size: weigh the kinds — W multiplies a kind's default amount (0 = none); "
                         "KIND = an extension (csv, docx, sqlite …), a group (text source binary image office "
                         "archive database) or a shape (sparse empty hardlink symlink names deep every-type)")
    ap.add_argument("--size-distribution", metavar="small=S,medium=M,large=L", default="",
                    help="with --size: the shares of the bytes in small, medium and large files (normalized)")
    ap.add_argument("--depth", type=int, default=0, metavar="N",
                    help="with --size: the deep chain's levels (default 64)")
    ap.add_argument("--keep", action="store_true",
                    help="with --size: keep the tree when it is the one these parameters make (its manifest "
                         "says so), else generate it anew (--clean)")
    ap.add_argument("--adopt", action="store_true",
                    help="with --size: take the EXISTING tree as the one these parameters describe (its "
                         "journalled change steps undone where they can be, its current state the new base, "
                         "a manifest with these parameters) — nothing is generated")
    ap.add_argument("--need-free-gb", type=int, default=0, metavar="N",
                    help="with --size: refuse (exit 3) unless N GB stay free beside the tree it writes")
    ap.add_argument("--manifest", metavar="FILE", help="the volume manifest (default: <dir>.manifest.json)")
    ap.add_argument("--check", action="store_true",
                    help="exit 0 when the volume tree is the one its manifest describes (with --size/--seed: "
                         "made with those parameters too)")
    ap.add_argument("--jobs", type=int, default=0, metavar="N",
                    help="with --size: writer processes (default: the cores, at most 8) — the tree is the same for any N")
    ap.add_argument("--reset", action="store_true",
                    help="undo every change step applied to a volume tree: it is its base state again")
    ap.add_argument("--change", metavar="STEP",
                    help="apply ONE deterministic change step to a volume tree, for a delta: "
                         "modify | add | delete | rename | attrs (together ~3%% of the data)")
    ap.add_argument("--round", type=int, default=1, metavar="N",
                    help="with --change: the round of change steps (default 1); a later round changes paths no "
                         "earlier step touched, with a seed and a later mtime of its own")
    ap.add_argument("--mark", metavar="NAME",
                    help="save the volume tree's index as it is now under NAME (beside the base index)")
    ap.add_argument("--since", metavar="NAME",
                    help="with --change-report: compare with the mark NAME instead of the base")
    ap.add_argument("--change-report", action="store_true",
                    help="what a crawl diff must find: the volume tree compared with its base "
                         "(added, changed, deleted, unchanged entries) and the change steps applied")
    if "--steps" in sys.argv:
        for i, (kind, what, _) in enumerate(STEPS, 1):
            print(f"{i:2d}  {kind:<9} {what}")
        return 0
    a = ap.parse_args()
    if a.size is not None or a.check or a.reset or a.change or a.change_report or a.mark:
        return volume_main(a)
    S = pathlib.Path(a.dir)
    if a.step is not None:
        if not S.is_dir():
            raise SystemExit(f"error: {S} is not a tree to edit")
        print(f"{S}: {apply_step(S, a.step, a.seed)}")
        return 0
    if a.clean and S.exists():
        import shutil

        shutil.rmtree(S)
    S.mkdir(parents=True, exist_ok=True)
    build(S, SCALES[a.scale], a.seed)
    print(f"{S}: {summary(S)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
