# Contributing

Read the [proof boundary](SOUNDNESS.md) and [security limits](SECURITY.md). Keep the event codes and raw payload conventions stable. Changes to byte handling need a matching AnTT definition, a checked contract and an example exercising the boundary case.

Run the [README commands](README.md#build-and-compare) on Linux. Record the compiler revision, test counts and any intentionally different upstream behavior. Include synthetic examples only. Avoid checking in fixture output, build caches or machine-specific configuration.

For proof review, change a single computation in an isolated checkout while preserving the contract. Confirm that a real build refuses the changed value or opens a contract goal. Syntax errors and infrastructure failures do not establish proof coverage.
