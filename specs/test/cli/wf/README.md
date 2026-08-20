# util — scenario workflows

One yaml per scenario: the command SEQUENCE it drives, with its
assertions. Executed by wfty/wfen like any other workflow, and validated
by `check-wf-templates` — a scenario naming a bad flag fails the gate
rather than failing at step N.
