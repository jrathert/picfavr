# Project guidance

## Readability

Write code that is easy to follow for a reader who knows Rust and its core concepts, including ownership, borrowing, `Option`, and `Result`, but may be unfamiliar with this codebase.

- Prefer clear names and explicit intermediate variables when they make the data flow, types, or error handling easier to understand.
- In particular, break up long method or iterator chains when they combine several transformations, type changes, or error-handling decisions. Name intermediate results for what they represent.
- Keep straightforward expressions and short, familiar chains concise; verbosity by itself does not improve readability.
- Make error handling visible. Use conversions such as `.ok()` only when discarding the error is intentional and appropriate, and make that intent clear when it might surprise a reader.
- Add comments to explain intent, constraints, or non-obvious behavior. Avoid comments that merely restate what the next line of code already says.

When choosing between a compact expression and a more explicit form, prefer the form that makes the code's behavior easiest to understand and maintain.
