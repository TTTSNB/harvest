//! Every IRI the records use, each with the model version it came in.

pub const H: &str = "https://github.com/TTTSNB/harvest/ns#";
pub const ID: &str = "https://github.com/TTTSNB/harvest/id/";
pub const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
pub const PROV_USED: &str = "http://www.w3.org/ns/prov#used";
pub const PROV_GENERATED_BY: &str = "http://www.w3.org/ns/prov#wasGeneratedBy";
pub const PROV_ENDED_AT: &str = "http://www.w3.org/ns/prov#endedAtTime";

/// The newest version this build writes and reads.
pub const MODEL_VERSION: u32 = 1;

macro_rules! terms {
    ($($name:ident = $local:literal $since:literal,)*) => {
        $(pub const $name: &str = concat!("https://github.com/TTTSNB/harvest/ns#", $local);)*
        /// Every `h:` term with the version it came in.
        pub const TERMS: &[(&str, u32)] = &[$(($name, $since),)*];
    };
}

terms! {
    DOCUMENT = "Document" 1, READING = "Reading" 1, STATEMENT = "Statement" 1, LINE_CLASS = "Line" 1,
    VALUE = "Value" 1, ACCOUNT_CLASS = "Account" 1, CATEGORY_CLASS = "Category" 1, TRANSACTION = "Transaction" 1,
    PART = "Part" 1, ANSWER = "Answer" 1, FILING_CLASS = "Filing" 1, OVERRIDE = "Override" 1, PAIRING = "Pairing" 1,
    ACCOUNT_CHOICE = "AccountChoice" 1, REPLACEMENT = "Replacement" 1, REMOVAL = "Removal" 1, UNDO = "Undo" 1,
    ACCEPTANCE = "Acceptance" 1, NOT_ACCOUNT = "NotAccount" 1,

    FILE_NAME = "fileName" 1, ADDED_AT = "addedAt" 1, BYTE_COUNT = "byteCount" 1, MEDIA_TYPE = "mediaType" 1,
    PAGE_COUNT = "pageCount" 1, CURRENT_READING = "currentReading" 1,
    NUMBER = "number" 1, READER_VERSION = "readerVersion" 1, METHOD = "method" 1, CONFIDENCE = "confidence" 1,
    UNDER = "under" 1, LAYOUT = "layout" 1, PROOF = "proof" 1, REFUSAL = "refusal" 1, REFUSED_AT = "refusedAt" 1,
    AGAINST = "against" 1,
    CONFIRMED_BY = "confirmedBy" 1, ACCOUNT = "account" 1, FROM = "from" 1, TO = "to" 1, SET_ASIDE = "setAside" 1,
    PRINTED_KIND = "printedKind" 1, REGION = "region" 1, PAIRED_WITH = "pairedWith" 1, PAIRED_BY = "pairedBy" 1,
    FOLLOWS = "follows" 1, PARTED_FROM = "partedFrom" 1, REFERENCE = "reference" 1, MERCHANT_CODE = "merchantCode" 1, CARD = "card" 1,
    OF = "of" 1, TEXT = "text" 1,
    MADE = "made" 1, POSTED = "posted" 1, DESCRIPTION = "description" 1, AMOUNT = "amount" 1,
    PREVIOUS_BALANCE = "previousBalance" 1, NEW_BALANCE = "newBalance" 1, PRINTED_TOTAL = "printedTotal" 1,
    REPORT_TOTAL = "reportTotal" 1, OPENING = "opening" 1, CLOSING = "closing" 1, ACCOUNT_ENDING = "accountEnding" 1,
    LABEL = "label" 1, KIND = "kind" 1,
    LINE = "line" 1, DATE = "date" 1, FILING = "filing" 1, HELD = "held" 1,
    PART_OF = "partOf" 1, USE = "use" 1, CATEGORY = "category" 1,
    BY = "by" 1, CLICK = "click" 1, REASON = "reason" 1, ABOUT = "about" 1, UNDOES = "undoes" 1,
    FEE = "fee" 1, THROUGH = "through" 1, FIRST_BALANCE = "firstBalance" 1, ACCOUNT_NAME = "accountName" 1,
    PARTY_CLASS = "Party" 1, OWN_TAX_RETURN = "OwnTaxReturn" 1, OWNERSHIP = "Ownership" 1, PAID_FROM = "PaidFrom" 1, ALWAYS = "Always" 1, JOIN = "Join" 1, SAME_MONEY = "SameMoney" 1, NOT_SAME = "NotSame" 1, NOT_JOINED = "NotJoined" 1, NO_STATEMENT = "NoStatement" 1, FILES_FROM_HISTORY = "FilesFromHistory" 1, CERTAINTY = "Certainty" 1,
    ROLE = "role" 1, SAYS = "says" 1, ENTITY = "entity" 1, USED_FOR = "usedFor" 1, SINCE = "since" 1, NOT_FROM = "notFrom" 1, UP_TO = "upTo" 1, AT_LEAST = "atLeast" 1, PAYEE = "payee" 1, OFFERED = "offered" 1, PAID_BY = "paidBy" 1, WITH = "with" 1, SIDE = "side" 1,
    ROWS = "rows" 1, OUT = "out" 1, INTO = "into" 1,
    MODEL_VERSION_OF = "modelVersion" 1,
    READS = "reads" 1,
    PAST_BOOK = "PastBook" 1, HEADING = "Heading" 1, ASK_AGAIN = "AskAgain" 1, YEAR = "year" 1,
    EXPORT = "Export" 1, FIGURE_CLASS = "Figure" 1,
    PAPER_NUMBER = "paperNumber" 1, EXPORT_NUMBER = "exportNumber" 1, WORKBOOK_HASH = "workbookHash" 1, PACKET_HASH = "packetHash" 1,
    PAPERS_ABOVE = "papersAbove" 1, EXPORTS_ABOVE = "exportsAbove" 1,
    WORKBOOK_NAME = "workbookName" 1, PACKET_NAME = "packetName" 1, ONLY_SUMS = "onlySums" 1, FIGURE = "figure" 1, PLACE = "place" 1, COUNT = "count" 1,
}

/// The facts a value node can carry: exactly one of them.
pub const FACTS: [&str; 14] = [MADE, POSTED, DESCRIPTION, AMOUNT, PREVIOUS_BALANCE, NEW_BALANCE, PRINTED_TOTAL, REPORT_TOTAL, OPENING, CLOSING, ACCOUNT_ENDING, FEE, FIRST_BALANCE, ACCOUNT_NAME];

/// The classes, apart from the properties that share their words.
pub mod class {
    pub const DOCUMENT: &str = super::DOCUMENT;
    pub const READING: &str = super::READING;
    pub const STATEMENT: &str = super::STATEMENT;
    pub const LINE: &str = super::LINE_CLASS;
    pub const VALUE: &str = super::VALUE;
    pub const ACCOUNT: &str = super::ACCOUNT_CLASS;
    pub const CATEGORY: &str = super::CATEGORY_CLASS;
    pub const TRANSACTION: &str = super::TRANSACTION;
    pub const PART: &str = super::PART;
    pub const ANSWER: &str = super::ANSWER;
    pub const FILING: &str = super::FILING_CLASS;
    pub const OVERRIDE: &str = super::OVERRIDE;
    pub const PAIRING: &str = super::PAIRING;
    pub const ACCOUNT_CHOICE: &str = super::ACCOUNT_CHOICE;
    pub const REPLACEMENT: &str = super::REPLACEMENT;
    pub const REMOVAL: &str = super::REMOVAL;
    pub const UNDO: &str = super::UNDO;
    pub const ACCEPTANCE: &str = super::ACCEPTANCE;
    pub const NOT_ACCOUNT: &str = super::NOT_ACCOUNT;
    pub const PARTY: &str = super::PARTY_CLASS;
    pub const OWN_TAX_RETURN: &str = super::OWN_TAX_RETURN;
    pub const OWNERSHIP: &str = super::OWNERSHIP;
    pub const PAID_FROM: &str = super::PAID_FROM;
    pub const ALWAYS: &str = super::ALWAYS;
    pub const JOIN: &str = super::JOIN;
    pub const SAME_MONEY: &str = super::SAME_MONEY;
    pub const NOT_SAME: &str = super::NOT_SAME;
    pub const NOT_JOINED: &str = super::NOT_JOINED;
    pub const NO_STATEMENT: &str = super::NO_STATEMENT;
    pub const FILES_FROM_HISTORY: &str = super::FILES_FROM_HISTORY;
    pub const CERTAINTY: &str = super::CERTAINTY;

    pub const PAST_BOOK: &str = super::PAST_BOOK;
    pub const HEADING: &str = super::HEADING;
    pub const ASK_AGAIN: &str = super::ASK_AGAIN;

    pub const EXPORT: &str = super::EXPORT;
    pub const FIGURE: &str = super::FIGURE_CLASS;

    pub const ALL: [&str; 36] = [
        DOCUMENT, READING, STATEMENT, LINE, VALUE, ACCOUNT, CATEGORY, TRANSACTION, PART, ANSWER, FILING, OVERRIDE, PAIRING, ACCOUNT_CHOICE, REPLACEMENT, REMOVAL, UNDO, ACCEPTANCE, NOT_ACCOUNT,
        PARTY, OWN_TAX_RETURN, OWNERSHIP, PAID_FROM, ALWAYS, JOIN, SAME_MONEY, NOT_SAME, NOT_JOINED, NO_STATEMENT, FILES_FROM_HISTORY, CERTAINTY,
        PAST_BOOK, HEADING, ASK_AGAIN, EXPORT, FIGURE,
    ];
}
