### Fixed

- **A function of one text given an array works on each item, as in
  Excel.** `LEN`, `UPPER`, `LEFT`, `MID`, `FIND`, `TEXT` and the other
  functions of one text read an array as one text, its printed form: with a
  column of eight one-letter texts, `SUM(LEN(d.t))` was 24, the length of
  `[b, A, a, B, c, b, C, a]`, and is 8; `SUMPRODUCT(--(UPPER(d.t) = "B"))`
  was 0 and is 3; `LEN({"hello"})` was 7 and is 5.
  <!-- test: a_function_of_one_text_works_on_each_item -->
- **A function of one number given an array works on each item, as in
  Excel.** `MOD`, `ABS`, `ROUND`, `INT`, `SQRT`, `SIN` and the other
  functions of one number refused an array: `SUM(MOD({1;2;3}, 2))` was
  "MOD requires numbers" and is 2, and
  `FILTER(SEQUENCE(10), MOD(SEQUENCE(10), 2) = 0)` keeps the even numbers.
  Two arrays pair up item by item, and a single value goes with each item.
  `CONCATENATE`, a function of one value in Excel, gives one text per item
  of an array where it joined them all as `CONCAT` does.
  An item whose result is an error still fails the whole formula, naming
  the item, as Forge cannot yet keep an error inside one item. So that no
  answer is wrong in silence, `ISNUMBER`, `ISERROR`, `IFERROR` and the other
  functions that read an error as an answer refuse such an item's error
  until then (roadmap E-ERROR-IN-AN-ITEM):
  `SUMPRODUCT(--ISNUMBER(FIND("B", UPPER(d.t))))` (Excel 3) and
  `SUM(IFERROR(SQRT({4;-1}), 0))` (Excel 2) are refused.
  <!-- test: a_function_of_one_number_works_on_each_item -->
