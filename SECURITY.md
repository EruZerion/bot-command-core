# Security Policy

## Supported versions

| Version | Supported |
|---------|-----------|
| 0.1.x   | ✅        |

## Reporting a vulnerability

Please **do not** open a public issue for security problems.

Report privately via GitHub's
[private vulnerability reporting](https://docs.github.com/en/code-security/security-advisories/guidance-on-reporting-and-writing-information-about-vulnerabilities/privately-reporting-a-security-vulnerability)
on this repository (Security tab → "Report a vulnerability"), or contact the
maintainer directly if you already have their details.

Include:

- a description of the issue and its impact
- steps to reproduce (a failing test is ideal)
- affected version/commit
- any suggested fix

You can expect an acknowledgement within a few days and a fix or mitigation
plan for confirmed issues. Reporters are credited in the release notes unless
they ask not to be.

## Scope notes

This library processes untrusted chat text. Areas of interest include:

- parser edge cases that could panic on malformed input (unterminated quotes,
  lone backslashes, multi-byte characters)
- registry inconsistencies that let one command shadow another
- cooldown bookkeeping that could be bypassed

Panics on arbitrary input are considered bugs worth reporting.
