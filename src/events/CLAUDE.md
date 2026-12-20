# events/

Slack never resends an event the daemon has acknowledged, and an edit, a deletion or a reaction cannot be read back from history. What is lost here is lost for good.

- **Never lose an event silently.** Every drop, skip and shortened recovery window is counted or reported.
- **Commit last.** `state.commit_event` runs only after the event is stored and delivered, so a crash delivers it again instead of losing it.
- **`state.db` and `events.db` migrate forward and are never rebuilt**, unlike the cache. Keep them out of `cache_dir`, which is rebuilt.
- **Never adopt a store by its name or contents.** A store belongs to the endpoint, profile, workspace and user in `owner.rs`. One without that identity stays where it is and is not imported, because it can hold another workspace's messages.
- **Never connect a development build with a running daemon's app token.** Slack splits an app's events across its connections, and the lock covers only one profile directory, so the real daemon loses what the other one receives.
- **`daemon stop` leaves a request in `state.db` and never signals the recorded PID**, which may belong to another process by then.

A new event kind also goes in the Event Subscriptions list of both READMEs, or users never subscribe their app to it.
