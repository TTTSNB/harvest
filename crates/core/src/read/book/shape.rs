//! From sheet to rows (`docs/specs/W2-workbooks.md` section 4). A row is only what the sums on its
//! sheet prove: no word, title or name of a sheet decides what a sheet is. Words are only copied, as
//! a row's name, its heading and what it was paid with.
use super::{
    sums::{fits, parse, Added, Area, Factor, Formula, Number, Numbers},
    Book, BookError, Cell, Grid, Outcome, PastRow, Shape, Sheet, Sort, Total, Value, Work,
};
use crate::{money::Money, rows::Region, table::cell_region};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// A heading or a name is cut here: one long text may stand for any number of rows.
const MAX_CHARS: usize = 200;
/// Column sums in one row that can make a sheet of columns.
const ROW_OF_SUMS: usize = 5;
/// Rows of products that can make a sheet of lines.
const LINES: usize = 3;
/// The highest number that is taken for how often.
const MOST_TIMES: i64 = 60;

/// `(row, column)`: cells are looked up and listed in the order they are read by a person.
type At = (u32, u32);

/// One sum of a sheet.
struct Sum {
    at: At,
    areas: Vec<Area>,
    says: Option<i64>,
    adds: Added,
    /// The one column it adds, if it names no other and not itself.
    column: Option<u32>,
    /// The one row it runs along, over two columns or more.
    along: Option<u32>,
}

impl Sum {
    fn fits(&self) -> bool {
        self.says.is_some_and(|says| fits(says, self.adds))
    }

    /// Its stored total is not zero, or is not stored.
    fn counts(&self) -> bool {
        self.says != Some(0)
    }
}

/// One sheet with what its formulas say.
struct Page<'a> {
    grid: &'a Grid,
    cells: HashMap<At, &'a Cell>,
    formulas: HashMap<At, Formula>,
    sums: Vec<Sum>,
    numbers: Numbers,
    /// For each number: whether any sum names it, and the first column sum that does.
    covered: BTreeMap<u32, Vec<(bool, Option<usize>)>>,
    /// The words of the first row.
    title: String,
}

fn money(cell: &Cell) -> Option<(i64, bool)> {
    match cell.value {
        Value::Money { cents, rough, .. } => Some((cents.cents(), rough)),
        _ => None,
    }
}

fn clipped(text: &str) -> String {
    text.trim().chars().take(MAX_CHARS).collect()
}

/// Without capitals, spaces and punctuation, `&` as `and`.
fn compared(text: &str) -> String {
    let all = text.to_lowercase().replace('&', "and");
    all.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// An amount too large for money is held at the largest: hostile files reach this.
fn held(cents: i128) -> Money {
    Money::from_cents(i64::try_from(cents).unwrap_or(if cents < 0 { -i64::MAX } else { i64::MAX }))
}

fn region(sheet: u32, (row, column): At) -> Region {
    Region { page: sheet, ..cell_region(column as usize, row) }
}

impl<'a> Page<'a> {
    /// The sheet as its cells and formulas say it, no sum added yet.
    fn new(grid: &'a Grid) -> Page<'a> {
        let mut cells = HashMap::new();
        let mut formulas = HashMap::new();
        let mut numbers = Numbers::default();
        let mut title = Vec::new();
        let mut first_row_numbers = Vec::new();
        for cell in &grid.cells {
            let at = (cell.row, cell.column);
            cells.insert(at, cell);
            if let Some(text) = &cell.formula {
                formulas.insert(at, parse(text));
            }
            if cell.row == 1 && cell.value == Value::Words {
                title.push((cell.column, cell.text.as_str()));
            }
            let amount = money(cell);
            if cell.row == 1 && (amount.is_some() || cell.formula.is_some()) {
                first_row_numbers.push(cell.column);
            }
            if amount.is_some() || cell.formula.is_some() {
                let number = Number { row: cell.row, cents: amount.map(|a| a.0), rough: amount.is_some_and(|a| a.1) };
                numbers.0.entry(cell.column).or_default().push(number);
            }
        }
        for column in numbers.0.values_mut() {
            column.sort_by_key(|n| n.row);
        }
        title.sort_by_key(|t| t.0);
        // A cell of words directly left of a number or a formula names that number ("Total:"): it is
        // no part of the title, if other words are left.
        let names_a_number = |column: u32| first_row_numbers.contains(&column.saturating_add(1));
        if title.iter().any(|t| !names_a_number(t.0)) {
            title.retain(|t| !names_a_number(t.0));
        }
        let title = clipped(&title.iter().map(|t| t.1).collect::<Vec<_>>().join(" "));
        let covered = numbers.0.iter().map(|(&c, n)| (c, vec![(false, None); n.len()])).collect();
        Page { grid, cells, formulas, sums: Vec::new(), numbers, covered, title }
    }

    /// The sums, in the order a person reads them, each with its stored total.
    fn listed(&self) -> Vec<Sum> {
        let mut sums: Vec<Sum> = self
            .formulas
            .iter()
            .filter_map(|(&at, formula)| {
                let Formula::Sum(areas) = formula else { return None };
                let (row, column) = at;
                let own = |a: &Area| a.left == column && a.right == column && (row < a.top || row > a.bottom);
                let one = |a: &Area| a.left == a.right;
                let first = areas.first()?;
                let down = areas.iter().all(|a| one(a) && a.left == first.left);
                let apart = |a: &Area| !(a.left..=a.right).contains(&column) || !(a.top..=a.bottom).contains(&row);
                let below = down && areas.iter().all(apart);
                let flat = areas.iter().all(|a| a.top == first.top && a.bottom == first.top);
                let wide = areas.iter().any(|a| a.left != first.left || a.right != first.left);
                Some(Sum {
                    at,
                    areas: areas.clone(),
                    says: self.cells.get(&at).and_then(|c| money(c)).map(|m| m.0),
                    adds: Added::default(),
                    column: if areas.iter().all(own) { Some(column) } else { below.then_some(first.left) },
                    along: (flat && wide).then_some(first.top),
                })
            })
            .collect();
        sums.sort_by_key(|s| s.at);
        sums
    }

    /// Adds up every sum and marks what each one names.
    fn add_up(&mut self, added: &mut usize) -> Result<(), BookError> {
        self.sums = self.listed();
        let covered = &mut self.covered;
        for (i, sum) in self.sums.iter_mut().enumerate() {
            let by_column = sum.column;
            sum.adds = self.numbers.add(&sum.areas, added, |column, at, _| {
                if let Some(mark) = covered.get_mut(&column).and_then(|c| c.get_mut(at)) {
                    mark.0 = true;
                    if by_column.is_some() {
                        mark.1.get_or_insert(i);
                    }
                }
            })?;
        }
        Ok(())
    }

    fn is_sum(&self, at: At) -> bool {
        matches!(self.formulas.get(&at), Some(Formula::Sum(_)))
    }

    /// The rows of sums of columns: for each row, the sums that run down one column.
    fn column_sums(&self) -> BTreeMap<u32, Vec<&Sum>> {
        let mut rows: BTreeMap<u32, Vec<&Sum>> = BTreeMap::new();
        for sum in self.sums.iter().filter(|s| s.column == Some(s.at.1)) {
            rows.entry(sum.at.0).or_default().push(sum);
        }
        rows.retain(|_, sums| sums.len() >= ROW_OF_SUMS);
        rows
    }

    /// Whether a row of sums of columns is proved: enough of them fit to know the sheet by them.
    fn columns_proved(&self) -> bool {
        self.column_sums().values().any(|sums| {
            let nonzero = sums.iter().filter(|s| s.counts()).count();
            let fit = sums.iter().filter(|s| s.counts() && s.fits()).count();
            fit >= 3 && 2 * fit >= nonzero
        })
    }

    /// Half of the formulas point to other sheets, or more than half of the sums run along rows.
    fn repeats_by_its_formulas(&self) -> bool {
        let elsewhere = |f: &&Formula| matches!(f, Formula::Other { elsewhere: true });
        let linked = self.formulas.values().filter(elsewhere).count();
        if linked > 0 && 2 * linked >= self.formulas.len() {
            return true;
        }
        // One sum along the row of the column sums is a grand total, and counts for nothing.
        let down: HashSet<u32> = self.sums.iter().filter(|s| s.column == Some(s.at.1)).map(|s| s.at.0).collect();
        let grand = |s: &&Sum| s.along == Some(s.at.0) && down.contains(&s.at.0);
        let mut grands: HashMap<u32, usize> = HashMap::new();
        for sum in self.sums.iter().filter(grand) {
            *grands.entry(sum.at.0).or_default() += 1;
        }
        let alone = grands.values().filter(|&&n| n == 1).count();
        let along: Vec<&Sum> = self.sums.iter().filter(|s| s.along.is_some()).collect();
        // The total of each line of a list of payments is no copy of other sheets: where every sum along
        // a row is the total of its line, and the sums of the columns are proved too, the lines are rows.
        if !along.is_empty() && along.iter().all(|s| s.fits() || s.along == Some(s.at.0) && down.contains(&s.at.0)) && self.columns_proved() {
            return false;
        }
        2 * (along.len() - alone) > self.sums.len() - alone
    }

    /// Whether the sums of its columns are the totals of other sheets: of three at least. It lists
    /// no payment of its own, but the totals of those sheets by month, or by whatever it is by.
    fn repeats_sheets(&self, totals: &Totals) -> bool {
        let number = self.grid.number;
        self.column_sums().values().any(|sums| {
            let nonzero: Vec<i64> = sums.iter().filter(|s| s.counts()).filter_map(|s| s.says).collect();
            let elsewhere: Vec<&Vec<u32>> = nonzero.iter().filter_map(|says| totals.0.get(says)).collect();
            let found = elsewhere.iter().filter(|on| on.iter().any(|&n| n != number)).count();
            let sheets: BTreeSet<u32> = elsewhere.iter().flat_map(|on| on.iter().copied()).filter(|&n| n != number).collect();
            found >= 3 && 2 * found >= nonzero.len() && sheets.len() >= 3
        })
    }

    /// The words that head a column sum: at most two cells over the first line it adds, which is also
    /// between a sum on top and its lines, or else over the sum on top. Only where nothing is there,
    /// the words at most two cells under the lowest of the sum and its lines. What stands under a total is then a heading only when
    /// nothing heads the lines: a note under the totals, or the next block's headings, are not.
    fn heading(&self, sum: &Sum) -> Option<String> {
        let (row, column) = sum.at;
        let first = sum.areas.iter().map(|a| a.top).min().unwrap_or(row);
        let top = first.min(row);
        let bottom = sum.areas.iter().map(|a| a.bottom).fold(row, u32::max);
        let words_at = |row: Option<u32>| {
            let row = row?;
            let cell = self.cells.get(&(row, column)).filter(|c| c.value == Value::Words)?;
            let added = sum.areas.iter().any(|a| (a.top..=a.bottom).contains(&row) && (a.left..=a.right).contains(&column));
            (!added).then(|| clipped(&cell.text))
        };
        let over = [first.checked_sub(1), first.checked_sub(2), top.checked_sub(1), top.checked_sub(2)];
        let under = [bottom.checked_add(1), bottom.checked_add(2)];
        over.into_iter().chain(under).find_map(words_at)
    }

    /// The rows that hold five or more column sums with a heading each.
    fn totals_rows(&self) -> Vec<TotalsRow> {
        let mut rows: BTreeMap<u32, Vec<(usize, String)>> = BTreeMap::new();
        for (i, sum) in self.sums.iter().enumerate() {
            if sum.column != Some(sum.at.1) {
                continue;
            }
            if let Some(heading) = self.heading(sum) {
                rows.entry(sum.at.0).or_default().push((i, heading));
            }
        }
        rows.into_values()
            .filter(|sums| sums.len() >= ROW_OF_SUMS)
            .map(|sums| {
                let nonzero = sums.iter().filter(|s| self.sums[s.0].counts()).count();
                let fit = sums.iter().filter(|s| self.sums[s.0].counts() && self.sums[s.0].fits()).count();
                let failed = sums.iter().any(|s| self.sums[s.0].says.is_some() && !self.sums[s.0].fits());
                let headings = sums.iter().map(|s| compared(&s.1)).collect();
                TotalsRow {
                    strong: fit >= 3 && 2 * fit >= nonzero,
                    like: fit >= 1 && !failed,
                    headings,
                    sums,
                }
            })
            .collect()
    }
}

struct TotalsRow {
    sums: Vec<(usize, String)>,
    headings: Vec<String>,
    /// Enough of its sums fit to know the sheet by them.
    strong: bool,
    /// Enough to know it beside a sheet with the same row.
    like: bool,
}

/// What a sheet of one shape gives.
#[derive(Default)]
struct Read {
    rows: Vec<PastRow>,
    totals: Vec<Total>,
    outside: Vec<Region>,
}

/// The cells of each of these lines, each line's from left to right.
fn by_line<'a>(page: &Page<'a>, lines: &BTreeSet<u32>) -> BTreeMap<u32, Vec<&'a Cell>> {
    let mut found: BTreeMap<u32, Vec<&Cell>> = BTreeMap::new();
    for cell in page.grid.cells.iter().filter(|c| lines.contains(&c.row)) {
        found.entry(cell.row).or_default().push(cell);
    }
    for cells in found.values_mut() {
        cells.sort_by_key(|c| c.column);
    }
    found
}

/// Which columns of the lines say whom and when.
struct Columns {
    name: Option<u32>,
    day: Option<u32>,
}

/// Of the columns of a kind of cell, the one that `count` puts highest; of two, the left one.
fn most(found: &BTreeMap<u32, usize>, within: impl Fn(u32) -> bool, least: usize) -> Option<u32> {
    let mut best: Option<(u32, usize)> = None;
    for (&column, &count) in found.iter().filter(|(&c, &n)| within(c) && n >= least) {
        if best.is_none_or(|b| count > b.1) {
            best = Some((column, count));
        }
    }
    best.map(|b| b.0)
}

fn columns_of(lines: &BTreeMap<u32, Vec<&Cell>>, amounts: &BTreeSet<u32>) -> Columns {
    let mut texts: BTreeMap<u32, HashSet<&str>> = BTreeMap::new();
    let mut days: BTreeMap<u32, usize> = BTreeMap::new();
    for cell in lines.values().flatten().filter(|c| !amounts.contains(&c.column)) {
        match cell.value {
            Value::Words => {
                texts.entry(cell.column).or_default().insert(cell.text.trim());
            }
            Value::Day(_) => *days.entry(cell.column).or_default() += 1,
            _ => {}
        }
    }
    let texts: BTreeMap<u32, usize> = texts.into_iter().map(|(c, t)| (c, t.len())).collect();
    let (first, last) = (amounts.first().copied().unwrap_or(0), amounts.last().copied().unwrap_or(0));
    // Three different texts at least tell whom.
    let name = most(&texts, |c| c < first, 3).or_else(|| most(&texts, |c| c > last, 3));
    Columns { name, day: most(&days, |_| true, 1) }
}

/// Runs of 4 to 6 digits.
fn endings(text: &str) -> impl Iterator<Item = String> + '_ {
    let runs = text.split(|c: char| !c.is_ascii_digit());
    runs.filter(|r| (4..=6).contains(&r.len())).map(str::to_owned)
}

/// A row with what its line says beside its amount; the amount is filled in by the shape.
fn row_of(at: Region, line: &[&Cell], columns: &Columns, amounts: &BTreeSet<u32>) -> PastRow {
    let in_column = |column: Option<u32>| line.iter().find(|c| Some(c.column) == column);
    let day = line.iter().find_map(|c| match c.value {
        Value::Day(day) => Some((day, clipped(&c.text))),
        _ => None,
    });
    let written = in_column(columns.day).filter(|c| c.value == Value::Words).map(|c| clipped(&c.text));
    let other = |c: &&&Cell| c.value == Value::Words && Some(c.column) != columns.name && !amounts.contains(&c.column);
    PastRow {
        at,
        name: in_column(columns.name).filter(|c| c.value == Value::Words).map(|c| clipped(&c.text)),
        day: day.as_ref().map(|d| d.0),
        day_text: day.map(|d| d.1).or(written),
        paid_with: line.iter().filter(other).flat_map(|c| endings(&c.text)).collect(),
        heading: String::new(),
        amount: Money::ZERO,
        times: 1,
        sort: Sort::Payment,
    }
}

/// A product with a factor between 0 and 1: a bill that was shared.
fn shared(page: &Page<'_>, at: At) -> bool {
    let Some(Formula::Product(factors) | Formula::OfTwo(factors)) = page.formulas.get(&at) else { return false };
    factors.iter().any(|factor| {
        let value = match *factor {
            Factor::Number(n) => n,
            Factor::Cell(column, row) => match page.cells.get(&(row, column)).map(|c| c.value) {
                Some(Value::Money { number, .. }) => number,
                _ => 0.0,
            },
        };
        value.abs() > 0.0 && value.abs() < 1.0
    })
}

/// Whether the amount in a cell was worked out from other cells: it is then no payment of its own.
fn worked_out(page: &Page<'_>, at: At) -> bool {
    matches!(page.formulas.get(&at), Some(Formula::Sum(_) | Formula::Other { elsewhere: true }))
}

/// Money that leaves him is positive: the sign of all the amounts of a sheet together says which way
/// it was written. A row against it is money back.
struct Direction(i128);

impl Direction {
    fn of(together: i128) -> Direction {
        Direction(if together < 0 { -1 } else { 1 })
    }

    fn turned(&self, cents: i128) -> Money {
        held(cents * self.0)
    }

    fn row(&self, row: &mut PastRow, cents: i64) {
        row.amount = self.turned(i128::from(cents));
        if row.sort == Sort::Payment && row.amount < Money::ZERO {
            row.sort = Sort::Refund;
        }
    }

    /// A total that fits is told as its cells add up to it: the rounding of rough cents is no error.
    fn total(&self, sheet: u32, sum: &Sum, heading: &str) -> Option<Total> {
        let says = self.turned(i128::from(sum.says?));
        let adds = if sum.fits() { says } else { self.turned(sum.adds.cents) };
        Some(Total { at: region(sheet, sum.at), heading: heading.to_owned(), says, adds })
    }
}

/// Numbers in the columns of the amounts that no sum names.
fn outside(page: &Page<'_>, amounts: &BTreeSet<u32>) -> Vec<Region> {
    let mut found: Vec<At> = Vec::new();
    for column in amounts {
        let (numbers, marks) = (page.numbers.0.get(column), page.covered.get(column));
        for (number, mark) in numbers.into_iter().flatten().zip(marks.into_iter().flatten()) {
            let at = (number.row, *column);
            if !mark.0 && number.cents.is_some_and(|c| c != 0) && !page.is_sum(at) {
                found.push(at);
            }
        }
    }
    found.sort_unstable();
    found.into_iter().map(|at| region(page.grid.number, at)).collect()
}

/// A sheet with a column for each category, read by these rows of totals.
fn read_columns(page: &Page<'_>, rows: &[&TotalsRow]) -> Result<Read, BookError> {
    let totals: BTreeMap<At, (&Sum, &str)> = rows
        .iter()
        .flat_map(|r| &r.sums)
        .map(|(i, heading)| (page.sums[*i].at, (&page.sums[*i], heading.as_str())))
        .collect();
    let amounts: BTreeSet<u32> = totals.keys().map(|at| at.1).collect();
    // For each line, the columns that hold an amount a sum covers, and that column's heading.
    let mut lines: BTreeMap<u32, BTreeMap<u32, &str>> = BTreeMap::new();
    // These cells were counted when the sums were added.
    let mut again = 0;
    for (sum, heading) in totals.values() {
        page.numbers.add(&sum.areas, &mut again, |column, _, number| {
            if number.cents.is_some() && !totals.contains_key(&(number.row, column)) {
                lines.entry(number.row).or_default().insert(column, heading);
            }
        })?;
    }
    let cents = |row: u32, column: u32| page.cells.get(&(row, column)).and_then(|c| money(c)).map_or(0, |m| m.0);
    let together = lines.iter().flat_map(|(&row, of)| of.keys().map(move |&column| i128::from(cents(row, column))));
    let direction = Direction::of(together.sum());
    let cells = by_line(page, &lines.keys().copied().collect());
    let columns = columns_of(&cells, &amounts);
    let mut read = Read::default();
    for (&line, of) in &lines {
        let filled: Vec<u32> = of.keys().copied().filter(|&c| cents(line, c) != 0).collect();
        let Some(&column) = filled.first().or_else(|| of.keys().next()) else { continue };
        let at = (line, column);
        let beside = cells.get(&line).map_or(&[][..], Vec::as_slice);
        let mut row = row_of(region(page.grid.number, at), beside, &columns, &amounts);
        row.heading = of.get(&column).copied().unwrap_or_default().to_owned();
        row.sort = match () {
            () if filled.len() > 1 => Sort::Several,
            () if filled.is_empty() => Sort::Empty,
            () if worked_out(page, at) => Sort::Sum,
            () if shared(page, at) => Sort::Shared,
            () => Sort::Payment,
        };
        direction.row(&mut row, cents(line, column));
        read.rows.push(row);
    }
    let number = page.grid.number;
    read.totals = totals.values().filter_map(|(sum, heading)| direction.total(number, sum, heading)).collect();
    read.outside = outside(page, &amounts);
    Ok(read)
}

/// One line that is a price times how often.
struct Product {
    at: At,
    /// The columns of the two factors, the left one first.
    factors: [u32; 2],
    /// The sum of its own column that covers it.
    run: usize,
    /// The amount is the two factors multiplied, by its formula or typed so.
    multiplied: bool,
}

/// The products of one column, of the same two columns, that a sum of that column covers: the most
/// of them there are.
fn products(page: &Page<'_>) -> Vec<Product> {
    let mut found: BTreeMap<(u32, [u32; 2]), Vec<Product>> = BTreeMap::new();
    for (&(row, column), formula) in &page.formulas {
        let (Formula::Product(factors) | Formula::OfTwo(factors)) = formula else { continue };
        let [Factor::Cell(a, above), Factor::Cell(b, below)] = *factors else { continue };
        if above != row || below != row || a == b || a == column || b == column {
            continue;
        }
        if matches!(formula, Formula::OfTwo(_)) && !is_product(page, (row, column), [(row, a), (row, b)]) {
            continue;
        }
        let Some(numbers) = page.numbers.0.get(&column) else { continue };
        let Ok(place) = numbers.binary_search_by_key(&row, |n| n.row) else { continue };
        let Some((_, Some(run))) = page.covered.get(&column).and_then(|c| c.get(place)) else { continue };
        let factors = [a.min(b), a.max(b)];
        found.entry((column, factors)).or_default().push(Product { at: (row, column), factors, run: *run, multiplied: true });
    }
    // Of two as long, the left one.
    let mut best: Vec<Product> = Vec::new();
    for group in found.into_values() {
        if group.len() > best.len() {
            best = group;
        }
    }
    best.sort_by_key(|p| p.at);
    best
}

/// The products, and with them every other amount of their column that one of their sums adds: a result
/// he typed over the formula, or a number without factors. What a total counts is a line, so that the
/// lines of a sheet come to its total.
fn with_typed(page: &Page<'_>, mut lines: Vec<Product>) -> Vec<Product> {
    let Some(first) = lines.first() else { return lines };
    let (column, factors) = (first.at.1, first.factors);
    let runs: BTreeSet<usize> = lines.iter().map(|p| p.run).collect();
    let known: BTreeSet<u32> = lines.iter().map(|p| p.at.0).collect();
    let (Some(numbers), Some(marks)) = (page.numbers.0.get(&column), page.covered.get(&column)) else { return lines };
    for (number, mark) in numbers.iter().zip(marks) {
        let at = (number.row, column);
        let Some(run) = mark.1.filter(|run| runs.contains(run)) else { continue };
        if known.contains(&at.0) || page.cells.get(&at).and_then(|c| money(c)).is_none_or(|m| m.0 == 0) {
            continue;
        }
        lines.push(Product { at, factors, run, multiplied: is_product(page, at, factors.map(|f| (at.0, f))) });
    }
    lines.sort_by_key(|p| p.at);
    lines
}

/// Whether the stored result of a cell is the product of two others, to the cent.
fn is_product(page: &Page<'_>, at: At, factors: [At; 2]) -> bool {
    let value = |at: At| match page.cells.get(&at).map(|c| c.value) {
        Some(Value::Money { number, .. }) => Some(number),
        _ => None,
    };
    let (Some(result), [Some(a), Some(b)]) = (value(at), factors.map(value)) else { return false };
    (a * b - result).abs() <= 0.005_000_1
}

/// How often, as a cell says it: a whole number from 1 to 60.
fn whole(cell: Option<&&Cell>) -> Option<u32> {
    let (cents, rough) = money(cell?)?;
    let is = !rough && cents % 100 == 0 && (100..=MOST_TIMES * 100).contains(&cents);
    is.then(|| u32::try_from(cents / 100).ok()).flatten()
}

/// Which of the two factors is how often: the one that is a whole number from 1 to 60 on most lines.
/// Where both are on as many, nothing tells them apart.
fn often(page: &Page<'_>, lines: &[Product]) -> Option<usize> {
    let [first, second] = [0, 1].map(|side| {
        let cells = lines.iter().map(|p| page.cells.get(&(p.at.0, p.factors[side])));
        let present: Vec<_> = cells.filter(|c| c.and_then(|c| money(c)).is_some()).collect();
        let count = present.iter().filter(|c| whole(**c).is_some()).count();
        (2 * count > present.len()).then_some(count)
    });
    (first != second).then_some(usize::from(second > first))
}

/// The lines with a cell that each run covers: of two runs over one line, the first. Each line is
/// taken once and each range looked up once, however many sums there are.
fn lines_of(page: &Page<'_>, runs: &BTreeSet<usize>) -> BTreeMap<u32, usize> {
    let mut left: BTreeSet<u32> = page.grid.cells.iter().map(|c| c.row).collect();
    let mut found = BTreeMap::new();
    for &run in runs {
        for area in &page.sums[run].areas {
            let inside: Vec<u32> = left.range(area.top..=area.bottom).copied().collect();
            for row in inside {
                left.remove(&row);
                found.insert(row, run);
            }
        }
    }
    found
}

/// A sheet of one category: a line for each shop or bill, and the sums of one column over them.
fn read_lines(page: &Page<'_>, heading: &str) -> Read {
    let lines = with_typed(page, products(page));
    let Some(first) = lines.first() else { return Read::default() };
    let (column, factors) = (first.at.1, first.factors);
    let amounts: BTreeSet<u32> = factors.into_iter().chain([column]).collect();
    let runs: BTreeSet<usize> = lines.iter().map(|p| p.run).collect();
    let run_of = lines_of(page, &runs);
    let cells = by_line(page, &run_of.keys().copied().collect());
    let product_lines: BTreeSet<u32> = lines.iter().map(|p| p.at.0).collect();
    let own = cells.iter().filter(|c| product_lines.contains(c.0)).map(|(&r, c)| (r, c.clone())).collect();
    let columns = columns_of(&own, &amounts);

    let cents = |row: u32, column: u32| page.cells.get(&(row, column)).and_then(|c| money(c)).map_or(0, |m| m.0);
    let direction = Direction::of(lines.iter().map(|p| i128::from(cents(p.at.0, column))).sum());
    let side = often(page, &lines);
    let mut read = Read::default();
    // The names, carried down from line to line within a run.
    let mut names = cells.iter().filter_map(|(&line, of)| {
        let name = of.iter().find(|c| Some(c.column) == columns.name && c.value == Value::Words)?;
        Some((line, clipped(&name.text)))
    });
    let mut next = names.next();
    let mut carried: Option<(Option<usize>, String)> = None;
    for product in &lines {
        let line = product.at.0;
        while let Some((at, name)) = next.take_if(|n| n.0 <= line) {
            carried = Some((run_of.get(&at).copied(), name));
            next = names.next();
        }
        let beside = cells.get(&line).map_or(&[][..], Vec::as_slice);
        let mut row = row_of(region(page.grid.number, product.at), beside, &columns, &amounts);
        row.name = carried.as_ref().filter(|c| c.0 == Some(product.run)).map(|c| c.1.clone());
        row.heading = heading.to_owned();
        let counted = cents(line, column);
        let how_often = side.and_then(|s| whole(page.cells.get(&(line, factors[s]))));
        let price = side.map(|s| (line, factors[1 - s]));
        let amount = match () {
            () if counted == 0 => (Sort::Empty, 0),
            () if matches!(page.formulas.get(&product.at), Some(Formula::Sum(_))) => (Sort::Sum, counted),
            () if !product.multiplied => (Sort::Estimate, counted),
            () if factors.into_iter().any(|f| worked_out(page, (line, f))) => (Sort::Sum, counted),
            () if shared(page, product.at) => (Sort::Shared, counted),
            () => match (how_often, price.and_then(|at| page.cells.get(&at)).and_then(|c| money(c))) {
                (Some(times), Some((price, _))) => {
                    row.times = times;
                    (Sort::Payment, price)
                }
                _ => (Sort::Estimate, counted),
            },
        };
        row.sort = amount.0;
        direction.row(&mut row, amount.1);
        read.rows.push(row);
    }
    let number = page.grid.number;
    read.totals = runs.iter().filter_map(|&r| direction.total(number, &page.sums[r], heading)).collect();
    read.outside = outside(page, &BTreeSet::from([column]));
    read
}

/// Sheets whose amounts repeat what another sheet adds up: half or more of those that are not zero.
/// A hidden sheet is not used and says nothing: for each total, the sheets that have a sum of it.
struct Totals(HashMap<i64, Vec<u32>>);

impl Totals {
    fn of(pages: &[Page<'_>]) -> Totals {
        let mut found: HashMap<i64, Vec<u32>> = HashMap::new();
        for page in pages.iter().filter(|p| !p.grid.hidden) {
            let number = page.grid.number;
            for (&at, formula) in &page.formulas {
                let says = page.cells.get(&at).and_then(|c| money(c)).map_or(0, |m| m.0);
                if says != 0 && matches!(formula, Formula::Sum(_)) {
                    let on = found.entry(says).or_default();
                    if !on.contains(&number) {
                        on.push(number);
                    }
                }
            }
        }
        Totals(found)
    }

    fn repeated_by(&self, page: &Page<'_>) -> bool {
        let amounts = page.grid.cells.iter().filter_map(money).map(|m| m.0).filter(|&c| c != 0);
        let other = |cents: &i64| self.0.get(cents).is_some_and(|on| on.iter().any(|&n| n != page.grid.number));
        let (all, found) = amounts.fold((0, 0), |(all, found), c| (all + 1, found + usize::from(other(&c))));
        found > 0 && 2 * found >= all
    }
}

/// What a sheet is, in the order of section 4, and what it gives.
fn read_sheet(
    page: &Page<'_>,
    totals: &[TotalsRow],
    vouched: &HashSet<&[String]>,
    heading: &str,
) -> Result<(Shape, Read), BookError> {
    let proved: Vec<&TotalsRow> =
        totals.iter().filter(|r| r.strong || r.like && vouched.contains(r.headings.as_slice())).collect();
    if !proved.is_empty() {
        return Ok((Shape::Columns, read_columns(page, &proved)?));
    }
    let lines = read_lines(page, heading);
    if lines.rows.len() >= LINES {
        if lines.rows.iter().all(|r| r.sort == Sort::Empty) {
            return Ok((Shape::NoAmounts, Read::default()));
        }
        return Ok((Shape::Lines, lines));
    }
    let every: Vec<&TotalsRow> = totals.iter().collect();
    let blank = !every.is_empty() && read_columns(page, &every)?.rows.iter().all(|r| r.sort == Sort::Empty);
    // A row of sums that says an amount is of no blank form.
    let zero = every.iter().flat_map(|r| &r.sums).all(|s| page.sums[s.0].says.unwrap_or(0) == 0);
    Ok((if blank && zero { Shape::NoAmounts } else { Shape::NoTotals }, Read::default()))
}

/// The heading of each sheet of one category: the words of its first row, or its name where there are
/// none or another sheet has the same.
fn headings(pages: &[Page<'_>]) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    // A hidden sheet is not used: it takes no title from a sheet that is.
    for page in pages.iter().filter(|p| !p.grid.hidden) {
        *seen.entry(compared(&page.title)).or_default() += 1;
    }
    let own = |page: &Page<'_>| {
        let words = compared(&page.title);
        let alone = !words.is_empty() && seen.get(&words) == Some(&1);
        if alone { page.title.clone() } else { clipped(&page.grid.name) }
    };
    pages.iter().map(own).collect()
}

pub(super) fn book(grids: &[Grid], work: &mut Work) -> Result<Book, BookError> {
    let mut pages: Vec<Page<'_>> = grids.iter().map(Page::new).collect();
    for page in pages.iter_mut().filter(|p| !p.grid.hidden) {
        page.add_up(&mut work.added)?;
    }
    let repeated = Totals::of(&pages);
    let summary: Vec<bool> =
        pages.iter().map(|p| !p.grid.hidden && (p.repeats_by_its_formulas() || repeated.repeated_by(p) || p.repeats_sheets(&repeated))).collect();
    let used = |i: usize| !pages[i].grid.hidden && !summary[i];
    let totals: Vec<Vec<TotalsRow>> =
        pages.iter().enumerate().map(|(i, p)| if used(i) { p.totals_rows() } else { Vec::new() }).collect();
    let vouched: HashSet<&[String]> =
        totals.iter().flatten().filter(|r| r.strong).map(|r| r.headings.as_slice()).collect();
    let mut sheets = Vec::new();
    for (i, (page, heading)) in pages.iter().zip(headings(&pages)).enumerate() {
        let (shape, read) = match () {
            () if page.grid.hidden => (Shape::Hidden, Read::default()),
            () if summary[i] => (Shape::Summary, Read::default()),
            () => read_sheet(page, &totals[i], &vouched, &heading)?,
        };
        let (number, name) = (page.grid.number, page.grid.name.clone());
        sheets.push(Sheet { number, name, shape, rows: read.rows, totals: read.totals, outside: read.outside });
    }
    let count = |shape| sheets.iter().filter(|s| s.shape == shape).count();
    let outcome = match () {
        () if count(Shape::Columns) >= 1 || count(Shape::Lines) >= 2 => Outcome::Past,
        () if count(Shape::NoAmounts) >= 1 => Outcome::Blank,
        () => Outcome::Other,
    };
    Ok(Book { outcome, sheets })
}
