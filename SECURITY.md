# Reporting a vulnerability

Use the repository's **Security → Report a vulnerability** option when available,
or contact the repository owner privately using their GitHub profile. Include the
rustycli version, operating system, minimal redacted input and observed impact.

## Scope

The current main branch receives security fixes. Configuration contains literal
selectors, regexes and presentation rules. A child runs with the invoking user's
permissions, environment and working directory. Review commands before running
them. The executable performs no network communication of its own.

Captured output can contain secrets. Filtering uses OS temporary files that
are removed on close. Stats entries contain a basename and numeric measurements
with a UTC timestamp. Disable statistics with `[stats]` and `enabled = false`.
