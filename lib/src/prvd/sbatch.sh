#!/bin/sh
# `aoex util prvd-sbatch` — minimal Slurm stand-in for workload-manager
# scenarios (compiled into aoex-util and run by /bin/sh; it was
# util/bin/ao-prvd-sbatch): executes the generated batch script(s) locally.
# An --array submission runs every task sequentially with
# SLURM_ARRAY_TASK_ID set; anything else (a dependency / gather job) runs
# once. Prints a job id, like sbatch. PKMG_SBATCH_BIN='aoex util
# prvd-sbatch' drives the WM path clusterless.
array=""
for a in "$@"; do
  case "$a" in --array=*) array="${a#--array=}" ;; esac
  script="$a"
done
if [ -n "$array" ]; then
  range="${array%%\%*}"   # strip optional %concurrency
  hi="${range#*-}"
  i=0
  while [ "$i" -le "$hi" ]; do
    SLURM_ARRAY_TASK_ID=$i sh "$script" 1>&2 || exit 1
    i=$((i + 1))
  done
else
  sh "$script" 1>&2 || exit 1   # dependency / gather job
fi
echo 1000
