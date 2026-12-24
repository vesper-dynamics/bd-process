# Security boundary

Read only bounded status records. Never collect argv or environment values. A PID can be reused. Distinguish unreadable rows, no matches and unavailable memory.

Use a private channel to notify the maintainer of suspected vulnerabilities. Include the affected revision, synthetic reproduction and impact. Omit personal paths, credentials, histories, raw prompts and machine identifiers. Avoid public disclosure of sensitive details while a report is under review.

This development line has no supported production release. Review [current limits](ROADMAP.md) before deployment.
