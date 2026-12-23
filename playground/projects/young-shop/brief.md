You started this tea shop with a friend two weeks ago.

- What hurts: prices went out wrong once, and nobody could say where they
  are worked out.
- `src/utils/` was meant for small helpers. The pricing rules ended up in
  it, and you know that is a bad place for them.
- `src/core/` sounds important and is not: it is a logger and a config
  reader.
- `src/cart/` and `src/checkout/` are really one thing, buying something.
- The mail templates are your friend's, who does not write code.
