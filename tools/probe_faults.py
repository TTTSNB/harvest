"""Puts one deliberate fault into the code: do the tests notice?"""
import sys
FAULTS = {'M1': ('crates/core/src/model/pair.rs', 'Kind::Hold => 1,', 'Kind::Hold => 0,'),
 'M10': ('crates/core/src/model/intake.rs', '.count() >= 3 && 3 * of_those >= 2 * on;', '.count() >= 1 && 3 * of_those >= 2 * on;'),
 'M11': ('crates/core/src/model/intake.rs', 'if !enough || denied.contains(account) {', 'if !enough {'),
 'M12': ('crates/core/src/model/pair.rs', 'new.posted.is_none() && !new.export)', 'new.posted.is_none())'),
 'M2': ('crates/core/src/model/pair.rs', 'Kind::Transfer => 2,', 'Kind::Transfer => 0,'),
 'M3': ('crates/core/src/model/state.rs',
        '(!l.asks, l.provisional, l.proof, l.number, l.place)',
        '(false, l.provisional, l.proof, l.number, l.place)'),
 'M3b': ('crates/core/src/model/state.rs', '(!l.asks, l.provisional, l.proof, l.number, l.place)', '(!l.asks, false, l.proof, l.number, l.place)'),
 'M4': ('crates/core/src/model/check.rs', '(first, last) = (first + 1, last - 1);', '(first, last) = (first + 0, last - 0);'),
 'M5': ('crates/core/src/model/intake.rs', '\n            && v.money(&answer, vocab::INTO)? == Some(shown.into);', ';'),
 'M6': ('crates/core/src/model/pair.rs', 'for alike in [true, false] {', 'for alike in [false, false] {'),
 'M7': ('crates/core/src/model/check.rs', 'holds.swap_remove(at);', 'let _ = (at, &mut holds);'),
 'M8': ('crates/core/src/model/intake.rs', 'v.int(&answer, vocab::ROWS)? == Some(shown.rows.into())', 'true'),
 'M9': ('crates/core/src/model/check.rs', 'last = last.min(paper.to.number() - LATE);', 'last = last.min(paper.to.number() - 0 * LATE);')}
path, old, new = FAULTS[sys.argv[1]]
text = open(path).read()
assert text.count(old) == 1
open(path, "w").write(text.replace(old, new))
