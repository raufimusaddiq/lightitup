# Security Policy

## Supported Versions

Only the latest release receives security fixes.

| Version | Supported |
| ------- | --------- |
| latest `0.2.x` | ✅ |
| older | ❌ |

## Reporting a Vulnerability

Please **do not** open a public issue for security problems.

Report privately through GitHub: **Security → Report a vulnerability** on this repository
(<https://github.com/raufimusaddiq/lightitup/security/advisories/new>).

Include what you found, the steps to reproduce it, and the version you tested. You can expect a first
reply within 7 days. Once a fix ships, the advisory is published with credit unless you prefer otherwise.

## Scope

Of particular interest: widget sandbox escapes (`asset://` path confinement, script runtimes, action
execution), the MCP / named-pipe control surface, the secret vault, and the signed release binaries.
