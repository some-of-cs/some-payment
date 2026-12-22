# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.1.x` | Yes |
| `< 0.1.0` | No |

## Reporting a Vulnerability

Please report suspected security vulnerabilities privately through [GitHub Security Advisories](https://github.com/some-of-cs/some-payment/security/advisories/new).

Do **not** open a public GitHub issue or pull request for security vulnerabilities.

### What to Expect

- **Acknowledgment**: Within 72 hours of submission.
- **Triage & Remediation**: Maintainers will validate the report, coordinate a fix, and publish an advisory once a patched release is available.

### What to Include

- Affected crate(s), version or commit SHA, and enabled Cargo features.
- A clear description of the vulnerability and potential impact.
- Minimal reproduction steps or an offline proof of concept (no live credentials or real customer data).

## Security Invariants

`some-payment` maintains the following baseline guarantees across the workspace:

- **Memory safety**: `#![forbid(unsafe_code)]` across all workspace crates and examples.
- **Secret & PII hygiene**: Redacted `Debug` and `Display` implementations for sensitive fields, paired with `zeroize` on sensitive material.
- **Constant-time verification**: Constant-time signature comparison in webhook verification paths to prevent timing side-channels.
- **Raw-byte webhook handling**: Webhook signatures are verified against raw request bytes with explicit payload size caps before parsing.
- **Fail-closed capabilities**: Unsupported operations return `PaymentError` with `ErrorKind::Unsupported` without issuing network calls.
