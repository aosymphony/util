---
translated_from: {source: ../README.md, sha256: 8a3c8a9ae5bcf9f41c259068c3e3b5a7059e548ca7a589db90ce74ced4a77ec2, lang: de}
---

# util — gemeinsame Utility-Kommandos

Utilities, die **Kommandos** sind, damit dasselbe Stück Verhalten von
drei Orten aus genutzt werden kann, die es vorher nicht teilen konnten:

* einem **Workflow-Schritt** (`command: aoex util testdata source --target "${SOURCE}"`),
* einem **Shell-Skript** in einem beliebigen Repo,
* dem Terminal eines Operators.

Alles wird als `aoex util …` aufgerufen (jede Familie
liefert ein Binary, `aoex-<family>`). Eine Form liegt hier:

* **`aoex-util`** — die Rust-CLI der Familie (`aoex util <command>`): `assert`
  (Feldzusicherungen über einem JSON-Dokument), `acquire port` (freie Ports für die
  eigenen Listener eines Tests, die Port 0 nicht nehmen können: unterhalb des ephemeren
  Bereichs des Kernels, als frei geprüft, für `--hold-secs` in `/tmp/ao-acquired-ports`
  beansprucht, damit zwei Tests nie denselben bekommen; `--count N`, `--protocol tcp|udp`;
  `acquire_port` der Shell-Bibliothek ruft es auf) und `testdata` — der
  Testdaten-Generator als Kommando, jede Stellschraube des Layouts ein Parameter (`--target`,
  `--size`, `--files`, `--mix KIND=W,…`, `--size-distribution
  small=S,medium=M,large=L`, `--small-max`, `--medium-max`, `--depth`,
  `--seed`, `--keep`, `--adopt`, `--need-free-gb`; eine nicht angegebene Stellschraube ist das
  Standard-Layout; `--size 20GB` schreibt einen VOLUMEN-Baum — jeder Dateityp und jede
  Größe, ≥ 200 000 kleine Dateien, ein Manifest daneben), oder `--scale
  tiny|small|demo|big` nur für den Baum mit jedem Typ (~40–105 Dateien, kein
  Manifest), mit seiner Laufkarte `specs/run/wf/base/testdata.yaml`. Was mit einem
  vorhandenen Baum getan wird, nennt zuerst das Kommando: `change testdata
  --data-step modify|add|delete|rename|attrs [--round N]` (ein aufgezeichneter
  Änderungsschritt; die fünf einer Runde besitzen disjunkte Pfade und Journale, daher
  laufen sie parallel), `reset testdata`, `mark testdata --name`, `report
  testdata [--mark]`, `check testdata --chain [--package-id] [--mark]`
  (der Änderungsbericht gegen den Crawl-Diff, den ein Paket aufgezeichnet hat), `edit
  testdata --edit-step N [--seed]` (einer der zehn Bearbeitungsschritte eines
  Scale-Baums); `testdata steps` sagt, was jeder Bearbeitungsschritt ändert. Die
  FIXTURES der Szenarien sind ebenfalls Unterkommandos: `source --target D` (der
  deterministische Baum aus drei Dateien, mit dem jedes pack-Szenario beginnt), `chain
  --source D --target C [--work W]` (eine daraus gepackte Kette, vom kompilierten
  `aoex pkgm pack --mode full --inline`) und `policy --target F --name N
  [--entry-source S] [--entry-target T]` (ein minimales prot-Richtliniendokument).
  Der Generator hinter `testdata` ist `scripts/make-testdata.py` (Python),
  vom Skriptschritt nach `$AO_HOME/util/scripts` installiert und von
  `aoex-util` ausgeführt — kein Kommando im PATH. Die Layouts der Demos sind
  Parameterrichtlinien von `testdata`, die die Demos setzen (`demo-source-1` für die
  5-GB-Demos, `-5`, und `demo-source-2` für ihre 1-GB-Voreinstellungen, `-1`: demo-ba-re-vf und
  demo-ba-sy-ba-re-vf von prot, demo-pkgm-pa-un-vf und
  demo-pkgm-pa-sy-pa-un-vf von pkgm); ein Demo-Schritt ist das Familienkommando selbst,
  das die Workflow-Engine als KINDLAUF des Demo-Laufs aufzeichnet, und
  der Bericht ist `aoex wfen report history RUN_ID` (die Prüfungen: `aoex util
  check testdata`, `aoex pkgm verify --reference`, `aoex pkgm check chain
  --head-from`); das Verzeichnis einer Kette auf der Platte ist `aoex pkgm locate chain`; ein
  Signaturschlüssel ist `aoex pkgm keygen`. Utility-Kommandos sind nicht nur für Tests — eine
  Zusicherung ist in einem Prüfschritt oder einem beliebigen Workflow ebenso zu Hause wie in einem
  Szenario.
  Die STELLVERTRETER für externe Programme sind ebenfalls Kommandos: `aoex util
  prvd-snap …` (ein Snapshot-Provider: create · supports-snapdiff · snapdiff ·
  release, durch Kopieren; sein Speicher ist AO_PRVD_SNAP_STORE) und `aoex util
  prvd-sbatch …` (das Submit von Slurm, das die Batch-Skripte lokal ausführt) —
  ihre Argumente sind die des externen Programms selbst, und sie verhalten sich, geben aus
  und enden so, wie es die ao-prvd-*-Skripte taten (ihr Text ist in
  aoex-util kompiliert und wird von /bin/sh ausgeführt). Eine Einstellung, die ein externes
  Programm wählt, nimmt eine KOMMANDOZEILE, daher nennt sie den Stellvertreter als Kommando:
  `PKGM_SBATCH_BIN='aoex util prvd-sbatch'` (`--workload slurm` von pkct),
  `AOEX_SNAP_BIN='aoex util prvd-snap'` (der Snapshot-Mechanismus von frze). util
  liefert keine Shell-Kommandos (kein `bin/`).

> **Utility** — direkt von einer Person genutzt, von keiner anderen Familie zum Laufen gebraucht, nicht einzeln verkauft · Oberflächen: **CLI** (`aoex util`), **Skripte** (`scripts/lib.sh`)

## Die Kommandos für Dateien, Prüfungen, Warten und Abrufen

Eine Demo, ein Beispiel und ein Test enthalten nur aoex-Kommandos.
Diese Kommandos nutzen sie dort, wo eine Shell-Zeile `echo >`, `cp`, `rm`, `mkdir`, `cat`, `grep`, `test`, `cmp`, `sha256sum`, eine `sleep`-Schleife oder `curl` nutzte.

| Kommando | was es tut | ersetzt |
|---|---|---|
| `aoex util write file --file F (--text T \| --from F2) [--append true] [--file-mode M]` | schreibt den Text (mit einem Zeilenumbruch am Ende) oder den Inhalt einer anderen Datei (`-` = die Pipe); keines von beiden = eine leere Datei; die Verzeichnisse über F werden angelegt | `echo T > F`, `printf … >> F`, `cat > F`, `touch F`, `chmod` |
| `aoex util copy file --source S --target T` | kopiert eine Datei auf einen Namen oder in ein vorhandenes Verzeichnis; der Modus bleibt erhalten | `cp S T` |
| `aoex util remove file --file F [--dry-run true]` | entfernt eine Datei oder einen Link; eine nicht vorhandene ist kein Fehler; ein Verzeichnis wird abgewiesen | `rm F`, `rm -f F` |
| `aoex util create directory --directory D [--file-mode M]` | legt das Verzeichnis mit den Verzeichnissen darüber an; ein vorhandenes ist kein Fehler | `mkdir -p D` |
| `aoex util show file --file F [--lines N \| --tail N]` | gibt die Datei aus, ihre ersten N oder ihre letzten N Zeilen | `cat F`, `head -n N F`, `tail -n N F` |
| `aoex util check text --file F (--contains S \| --matches RE) [--count N]` | eine Zeile enthält den Text oder passt auf den Ausdruck; `--count N`: genau N Zeilen tun es (0 = keine); `--count` allein: der Text hat N Zeilen; `-` = die Pipe | `grep -q`, `grep -c`, `! grep -q`, `wc -l` |
| `aoex util check file --file F (--exists [true\|false] \| --bytes N \| --min-bytes N \| --file-mode M \| --same-as F2 \| --sha256 H)` | jede genannte Prüfung trifft zu: sie ist da (eine Datei, ein Verzeichnis, ein Link) oder nicht, ihre Größe, ihr Modus, der Inhalt einer anderen Datei, ihr Digest | `test -e \| -f \| -d \| -s`, `stat`, `cmp`, `sha256sum` |
| `aoex util check command [--exit N] [--contains T] -- aoex …` | führt das aoex-Kommando aus und vergleicht seinen Exit-Code (0, sofern nicht genannt) und was es ausgegeben hat; eine Karte übergibt das Kommando als `--command-line "aoex …"` | `rc=0; aoex … \|\| rc=$?; test "$rc" -eq N`, `! aoex …` |
| `aoex util wait (--file F \| --port P [--host H] \| --url U) [--timeout S]` | endet in dem Moment, in dem die Datei da ist, der Port eine Verbindung annimmt oder die URL mit einem Status unter 400 antwortet; sieht alle 100 ms nach; 60s, sofern nicht genannt | `sleep N`, `until test -s F; do sleep 0.1; done` |
| `aoex util fetch url --url U [--method M] [--header 'K: V'…] [--header-file F…] [--data T \| --data-file F \| --form K=V…] [--query K=V…] [--user U:P] [--tls-ca F] [--tls-cert F] [--tls-key F] [--http-version 1.1\|2] [--follow true] [--headers-file F] [--print body\|status\|headers\|none] [--output-file F] [--expect-status N] [--timeout S]` | eine Anfrage (GET; POST, wo ein Body angegeben ist), der Body auf stdout oder in F oder was `--print` nennt; http:// mit eigenem Client, https:// über `curl` (Header und der Benutzer in einer Konfigurationsdatei 0600, nie auf seiner Kommandozeile); `--print status` ohne `--expect-status` endet bei jedem Status mit 0 | `curl -sf U`, `curl -o F U`, `curl -X M -H … -d …`, `curl -G --data-urlencode`, `curl -u`, `curl -D F`, `curl -L`, `curl -s -o /dev/null -w '%{http_code}'` |
| `aoex util check value --value V (--eq X \| --ne X \| --gt N \| --ge N \| --lt N \| --le N \| --empty true\|false)` | jede genannte Prüfung trifft zu; `--eq`/`--ne` vergleichen Ganzzahlen als Zahlen, sonst als Text; die Ordnungsprüfungen vergleichen Zahlen | `test "$a" = b`, `[ "$rc" -ne 0 ]`, `[ -n "$x" ]`, `[ -z "$x" ]` |
| `aoex util copy directory --source A --target B` | kopiert einen Baum mit Modi, Zeiten und Links als Links; B nicht da = die Kopie, B ein Verzeichnis = die Kopie geht als B/A hinein | `cp -r A B`, `cp -a A B` |
| `aoex util delete directory --directory D [--dry-run true]` | entfernt den Baum (eine angegebene Datei oder ein Link: diese); nicht da ist kein Fehler; `/`, ein leerer Wert und das Home-Verzeichnis werden abgewiesen | `rm -rf D` |
| `aoex util create token --bytes N [--format hex\|base64\|base64url] [--output-file F]` | N Zufallsbytes aus der Quelle des Systems, ausgegeben oder nach F geschrieben (Modus 0600) | `openssl rand -hex N`, `openssl rand -base64 N` |
| `aoex util check output --file F --golden G [--update true] [--redact RE=TOKEN…] [--dry-run]` | die Ausgabe (`-` = die Pipe) ist Zeile für Zeile der Text der Golden-Datei; `[..]` in einer Golden-Zeile = beliebiger Text, eine Zeile `...` = beliebig viele Zeilen; `--redact` ersetzt zuerst, was sich von Lauf zu Lauf ändert; `--update true` (oder `AO_GOLDEN_UPDATE=1`) schreibt G, wo es abweicht oder fehlt, ein passendes G bleibt; ein Unterschied wird als Zeilen-Diff gezeigt | Snapshots von trycmd / snapbox, `diff -u expected actual` |
| `aoex util create stand-in --program NAME --answers F --into DIR` | schreibt DIR/NAME, einen Stellvertreter für ein externes Programm, der aus der JSON-Tabelle F antwortet (`[{"args": RE, "stdout": T, "stderr": T, "exit": N}]`, der erste passende Eintrag; keiner: Exit 127) und jeden Aufruf aufzeichnet | ein Skript namens `ssh` vorn im PATH, `Mock` von ShellSpec, Stubs von bats |
| `aoex util check stand-in --program NAME --into DIR [--calls N] [--args-contain T]` | der Stellvertreter wurde aufgerufen (genau N-mal; mit `--args-contain` nur die Aufrufe, deren Wörter T enthalten) | `grep -c` auf einem selbst geschriebenen Aufrufprotokoll |

Jedes gibt eine Zeile aus, die sagt, was es getan hat (`show file` und `fetch url` geben den Inhalt aus); `--output json` liefert dasselbe als ein JSON-Objekt.
Die Exit-Codes sind für alle gleich.

| Exit | Bedeutung |
|---|---|
| 0 | erledigt; eine Prüfung: sie trifft zu; `wait`: die Bedingung trifft zu |
| 1 | nicht erledigt; eine Prüfung: sie trifft nicht zu, und `<command> failed: <what>: expected … found …` auf stderr sagt, was abwich; `wait`: die Frist ist abgelaufen; eine Datei, die nicht gelesen oder geschrieben werden kann |
| 2 | der Aufruf ist falsch: ein Parameter fehlt, zwei schließen einander aus, keine Prüfung genannt, ein Kommando, das kein aoex-Kommando ist |

`check command` führt nur aoex-Kommandos aus: Ein Szenario bleibt eine Liste von aoex-Kommandos.
Jede Prüfung — `check text`, `check file`, `check command`, `check output`, `check stand-in`, `assert` und `fetch url` — nimmt `--retry-timeout S [--retry-sleep S]`: Sie wird wiederholt (jede Sekunde, sofern nicht genannt), bis sie zutrifft oder die Zeit abgelaufen ist, und dann wird der letzte Befund mit der Zahl der Versuche gemeldet; was über die Pipe kommt, wird einmal gelesen und mit einer Wiederholung abgewiesen.
`assert --path` nimmt neben dem Punktpfad eine Teilmenge von JSONPath: `[*]` und `*` wählen jedes Element, `[N]` eines, `[?(@.state=='ok')]` (auch `!=`, `[?(@.note)]`) die Elemente, deren Feld den Wert hat; jeder Vergleich gilt für jedes gewählte Feld, und `--count N` verlangt genau N davon.
`fetch url --expect-json PATH=VALUE` prüft ein Feld des JSON-Bodys der Antwort (Exit 1 nennt es), `--capture NAME=PATH --capture-file F` schreibt Zeilen `NAME=value` für den nächsten Schritt.
`remove file`, `delete directory` und `check output --update` haben ihren eigenen Probelauf; `create stand-in`, `write file`, `copy file`, `copy directory`, `create directory`, `create token` und `fetch url` werden über das `--dry-run` des Routers vorab gezeigt; die Prüfungen, `show file` und `wait` sind Lesezugriffe und laufen unter einem Probelauf.
Ihre Szenarien sind `file-verbs`, `check-verbs`, `wait-fetch`, `tree-value-token`, `fetch-requests`, `assert`, `golden`, `retry` und `stand-in` (`specs/test/cli/wf`).

## Warum Kommandos und keine eingebundene Bibliothek

Die Flotte hatte diese schon als Funktionen in Testköpfen je Repo
(`make_source`, `make_chain`, …). Eine Funktion ist außerhalb der Shell, die sie
eingebunden hat, unsichtbar, also konnte ein Workflow-Schritt sie nicht aufrufen — und Szenarien
schrieben am Ende dieselbe `mkdir`/`printf`-Folge inline, genau die Duplizierung, die
die Regel der einen Quelle verhindern soll. Ein Kommando (`aoex util …`) ist von
überall aufrufbar, auch aus einem `managed:`-Schritt, der nur den PATH erhält.

## Vertrag

Jedes Kommando hier:

* nimmt seine Eingaben als **Flags** (ein leerer Wert ist „nicht angegeben“, da eine Karte
  jedes Flag übergibt), nie aus dem umgebenden Shell-Zustand;
* sagt, was falsch ist, und endet mit 2, wenn es falsch aufgerufen wird, sodass ein Workflow-Schritt
  mit einem lesbaren Grund fehlschlägt statt mit einem stillen No-op;
* ist idempotent, wo es sinnvoll möglich ist, sodass ein wiederholter Schritt sicher ist.

## Sie nutzen

Rufen Sie sie über den Dispatcher auf: `aoex util …`. Die Szenario-Sandbox
(`util/scripts/lib.sh`) verlinkt die gebauten `aoex-*`-Plugins automatisch in den
PATH des Falls.

## Abhängigkeiten / Abhängige

Dieses Repo (die Familie `util`) sitzt in zwei Abhängigkeitsgraphen. Die
Kantenkonvention in beiden: Eine Kante zeigt von der Abhängigkeit zum
Abhängigen, also sind Abhängigkeiten Eingangsnachbarn und Abhängige Ausgangsnachbarn.

**Der Rust-Graph** — Repos (Familien), die die Crates der anderen über
Git-Tag importieren:

- **rust-dependencies:** `clap` (`command-spec`, die gemeinsame
  Router-/Spec-Schicht) und `fndn`; der Generator ist
  Python (stdlib; PIL, wenn installiert), die Stellvertreter sind sh.
- **rust-dependents:** keine — kein nachgelagertes Repo (keine Familie) importiert ein
  `util`-Crate; Verbraucher rufen stattdessen `aoex util …` auf.

Eine Basiskarte hier: `testdata` (der Generator; Gruppe `prove`). Die
Demo-Beispielkarten und Szenarien anderer Familien rufen `aoex util testdata` auf
(und seine Unterkommandos `source`, `chain`, `policy`, `edit`); der
snapdiff-Nachweis von snap führt `aoex util prvd-snap` aus.

## Diagramme

- Jedes Bild unten erzeugt `aoex diag` aus einer Quelle, die AO hält — nie von Hand gezeichnet; `aoex diag export --docs` auf dieser Seite zeichnet sie neu, und die Gate-Prüfung check-doc-diagrams der Flotte schlägt bei einem veralteten Bild fehl.
- Die Begriffe: Ein DAG (gerichteter azyklischer Graph) hat Pfeile in eine Richtung und keinen Pfad, der zurückführt — eine Karte, eine Build-Reihenfolge, eine Kette; ein DG (gerichteter Graph) darf einen haben — die Abhängigkeiten der Familien, ein Netzwerk, ein Zustandsautomat.

- Als UML-Komponente: was sie nutzt, wer sie nutzt, die Daemons, die sie mitbringt.

<!-- diag:view uml_component_util -->
![UML: util — Komponenten](docs/diagrams/types/uml_component_util.svg)
