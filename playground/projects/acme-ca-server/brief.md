You maintain a self-hosted certificate server that small companies run
inside their own network. This brief is made up for the trial: it is not
the real maintainers' view.

- What hurts: contributors change how orders are handled and break
  renewals, because they do not see what else depends on it.
- The built-in CA is there so that a company can start without one. Bigger
  companies replace it with their own, so its interface may not change
  lightly.
- The web pages are read-only and optional. Few people use them.
- Postgres is the only database you will ever support.
- You do not want your directory layout changed.
