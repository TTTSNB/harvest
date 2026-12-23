//! Two accounts that look like one: the owner's safety net against counting everything twice.
use super::{
    facts,
    ids::*,
    intake::{alike, matches, Compared},
    lit,
    view::{Papers, View},
    vocab::{self, class},
    Model, QueryError,
};
use crate::read::{Date, Kind};
use oxigraph::model::NamedNode;
use std::{
    collections::{BTreeMap, HashSet},
    time::{Duration, Instant},
};

/// A file whose rows also stand on another account.
#[derive(Clone, PartialEq, Eq)]
pub struct LookAlike {
    pub file: DocumentId,
    /// The file's account first.
    pub accounts: [AccountId; 2],
    /// The first and last of the days compared.
    pub days: [Date; 2],
    pub same: u32,
    /// The lines compared: the file's, then the other account's.
    pub lines: [u32; 2],
    /// At most five.
    pub examples: Vec<[TransactionId; 2]>,
}

/// The files between two accounts, and which of the two would move.
#[derive(Clone, PartialEq, Eq)]
pub struct Twin {
    pub from: AccountId,
    pub to: AccountId,
    /// The files of `from` that look like `to`.
    pub files: Vec<LookAlike>,
    /// What "yes" files again under `to`: those, and the other files of `from` where nothing
    /// speaks for them staying.
    pub moves: Vec<DocumentId>,
    /// What "no" says: each file that looks like the other account of the two, either way round,
    /// so that the same rows are not asked about from the other side.
    pub not_from: Vec<(DocumentId, AccountId)>,
}

/// One line of a paper as it is compared.
struct Item {
    compared: Compared,
    charge: NamedNode,
    /// Holds and pending rows come and go, and a row paid elsewhere has its twin there on purpose.
    counts: bool,
}

/// A paper in force.
struct Sheet {
    document: NamedNode,
    reading: NamedNode,
    account: NamedNode,
    from: Date,
    to: Date,
    ending: bool,
    /// When its file was added, and the number of its reading, which orders files of one time.
    added: (i64, i64),
    ids: Option<Vec<NamedNode>>,
    lines: Vec<Item>,
}

impl Sheet {
    fn shares_days(&self, other: &Sheet) -> bool {
        self.from <= other.to && other.from <= self.to
    }
}

/// The lines of the papers in force, read a part at a time so that nothing waits long for it.
pub struct Scan {
    built_on: i64,
    sheets: Vec<Sheet>,
    /// (file, account) of every "not from that account" that stands.
    denied: HashSet<(NamedNode, NamedNode)>,
    at: usize,
    papers: Papers,
}

impl Scan {
    /// The file of one paper against the papers of one account.
    fn compare(&self, file: &Sheet, account: &NamedNode) -> Option<LookAlike> {
        let others: Vec<&Sheet> = self.sheets.iter().filter(|s| s.account == *account && s.shares_days(file)).collect();
        if others.is_empty() || self.denied.contains(&(file.document.clone(), account.clone())) {
            return None;
        }
        let day = |c: &Compared| c.0.or(c.1);
        let covered = |i: &&Item| {
            let both = |d: Date| (file.from..=file.to).contains(&d) && others.iter().any(|s| (s.from..=s.to).contains(&d));
            i.counts && day(&i.compared).is_some_and(both)
        };
        let mine: Vec<&Item> = file.lines.iter().filter(covered).collect();
        let mut seen = HashSet::new();
        let theirs: Vec<&Item> = others.iter().flat_map(|s| &s.lines).filter(covered).filter(|i| seen.insert(&i.charge)).collect();
        if mine.is_empty() || theirs.is_empty() {
            return None;
        }
        let compared = |items: &[&Item]| items.iter().map(|i| i.compared).collect::<Vec<_>>();
        let pairs = matches(&compared(&mine), &compared(&theirs));
        let same = pairs.iter().flatten().count();
        if !alike(same, mine.len(), theirs.len()) {
            return None;
        }
        let examples = mine.iter().zip(&pairs).filter_map(|(a, b)| {
            let b = theirs.get((*b)?)?;
            Some([TransactionId::parse(a.charge.as_str())?, TransactionId::parse(b.charge.as_str())?])
        });
        let days = mine.iter().filter_map(|i| day(&i.compared));
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        Some(LookAlike {
            file: DocumentId::parse(file.document.as_str())?,
            accounts: [AccountId::parse(file.account.as_str())?, AccountId::parse(account.as_str())?],
            days: [days.clone().min()?, days.max()?],
            same: count(same),
            lines: [count(mine.len()), count(theirs.len())],
            examples: examples.take(5).collect(),
        })
    }

    /// Every file that prints no account ending, against every other account.
    fn look_alikes(&self) -> Vec<LookAlike> {
        let accounts: BTreeMap<&str, &NamedNode> = self.sheets.iter().map(|s| (s.account.as_str(), &s.account)).collect();
        let mut out = vec![];
        for file in self.sheets.iter().filter(|s| !s.ending) {
            out.extend(accounts.values().filter(|a| ***a != file.account).filter_map(|a| self.compare(file, a)));
        }
        out
    }

    /// The files between each two accounts, with what "yes" would move.
    pub fn twins(&self) -> Vec<Twin> {
        let mut pairs: BTreeMap<[String; 2], Vec<LookAlike>> = BTreeMap::new();
        for found in self.look_alikes() {
            let mut key = found.accounts.clone().map(|a| a.as_str().to_owned());
            key.sort();
            pairs.entry(key).or_default().push(found);
        }
        pairs.into_values().filter_map(|found| self.twin(found)).collect()
    }

    fn twin(&self, found: Vec<LookAlike>) -> Option<Twin> {
        let of = |a: &AccountId| {
            let sheets = self.sheets.iter().filter(move |s| s.account.as_str() == a.as_str());
            (sheets.clone().count(), sheets.map(|s| s.added).min())
        };
        // Of those that could move, the one with fewer papers; then the one added later.
        let from = found.iter().map(|f| f.accounts[0].clone()).min_by_key(|a| {
            let (papers, first) = of(a);
            (papers, std::cmp::Reverse(first))
        })?;
        let not_from = found.iter().map(|f| (f.file.clone(), f.accounts[1].clone())).collect();
        let files: Vec<LookAlike> = found.into_iter().filter(|f| f.accounts[0] == from).collect();
        let to = files.first()?.accounts[1].clone();
        let asked: HashSet<&str> = files.iter().map(|f| f.file.as_str()).collect();
        let own: Vec<&Sheet> = self.sheets.iter().filter(|s| s.account.as_str() == from.as_str()).collect();
        let there: Vec<&Sheet> = self.sheets.iter().filter(|s| s.account.as_str() == to.as_str()).collect();
        // The rest moves along when no paper prints an ending and none speaks for staying.
        let stays = |s: &&Sheet| !asked.contains(s.document.as_str()) && there.iter().any(|t| s.shares_days(t));
        let all = !own.iter().any(|s| s.ending) && !own.iter().any(stays);
        let moves = own.iter().filter(|s| all || asked.contains(s.document.as_str()));
        let moves = moves.filter_map(|s| DocumentId::parse(s.document.as_str())).collect();
        Some(Twin { from, to, files, moves, not_from })
    }
}

impl Model {
    /// Begins to compare the accounts: the papers in force, their lines still to be read.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn scan(&self) -> Result<Scan, QueryError> {
        let papers = Papers::default();
        let v = View(self.records().store(), Some(&papers));
        let (mut sheets, mut denied) = (vec![], HashSet::new());
        for document in v.all_of(class::DOCUMENT)? {
            let Some(paper) = facts::in_force(v, &document)? else { continue };
            for answer in v.answers(&document, class::NOT_ACCOUNT)? {
                denied.extend(v.node(&answer, vocab::TO)?.map(|a| (document.clone(), a)));
            }
            let added = v.object(&document, vocab::ADDED_AT)?.and_then(|t| lit::read_time(&t)).map_or(0, |t| t.0);
            sheets.push(Sheet {
                added: (added, v.int(&paper.reading, vocab::NUMBER)?.unwrap_or(0)),
                account: paper.account,
                reading: paper.reading,
                from: paper.from,
                to: paper.to,
                ending: paper.ending.is_some(),
                ids: None,
                lines: vec![],
                document,
            });
        }
        Ok(Scan { built_on: self.records().len(), sheets, denied, at: 0, papers })
    }

    /// Reads lines for about `longest`. `true`: all are read. Records that changed since are
    /// read from the start.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn scan_on(&self, scan: &mut Scan, longest: Duration) -> Result<bool, QueryError> {
        if scan.built_on != self.records().len() {
            *scan = self.scan()?;
        }
        let began = Instant::now();
        let v = View(self.records().store(), Some(&scan.papers));
        while let Some(sheet) = scan.sheets.get_mut(scan.at) {
            let ids = match &sheet.ids {
                Some(ids) => ids,
                None => sheet.ids.insert(facts::lines_of_reading(v, &sheet.reading)?),
            };
            while let Some(id) = ids.get(sheet.lines.len()) {
                if began.elapsed() >= longest {
                    return Ok(false);
                }
                let line = facts::line(v, id)?;
                let counts = !matches!(line.kind, Kind::Hold | Kind::Pending) && v.text(id, vocab::THROUGH)?.is_none();
                let charge = facts::membership(v, id)?;
                sheet.lines.push(Item { compared: (line.made, line.posted, line.amount.cents()), charge, counts });
            }
            scan.at += 1;
        }
        Ok(true)
    }

    /// The files that look like another account, of the pairs with an account of `touched`.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn look_alikes(&self, touched: &[AccountId]) -> Result<Vec<LookAlike>, QueryError> {
        let mut scan = self.scan()?;
        while !self.scan_on(&mut scan, Duration::from_secs(1))? {}
        let mut found = scan.look_alikes();
        found.retain(|f| f.accounts.iter().any(|a| touched.contains(a)));
        Ok(found)
    }
}
