//! Port of CoreAccounting/OperationLink.swift.

use core_kit::{DateOnly, Uuid};

/// What an operation the app wrote by itself points back at, through
/// `transactions.external_id`:
///
/// * `reimb:<reimbursement>:surplus` — the surplus of a reimbursement, an income in Surcharges;
/// * `reimb:<reimbursement>:shortfall:<part>` — a shortfall, my expense;
/// * `sched:<payment>:<due date>` — «Mark as paid» of a scheduled payment for that due date;
/// * `reconcile:<reconciliation>` — the difference a reconciliation of one total recorded;
/// * `reconcile:<reconciliation>:<balance>` — the difference of one counted balance;
/// * `transfer:<transfer>:fee` — the fee of a transfer, an ordinary expense;
/// * `writeoff:<part>:<operation>` — what is left of a part paid for somebody else, written off.
///
/// Ids are kept as they are written, so a reimbursement and a write-off are compared by text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum OperationLink {
    Surplus { reimbursement: String },
    Shortfall { reimbursement: String, part: String },
    Scheduled { payment_id: Uuid, due: DateOnly },
    Reconciliation(Uuid),
    ReconciledBalance { reconciliation: Uuid, balance: Uuid },
    TransferFee(Uuid),
    RemainderWriteOff { part: String, operation: String },
}

fn lower(id: Uuid) -> String {
    id.uuid_string().to_lowercase()
}

impl OperationLink {
    pub fn from_external_id(external_id: Option<&str>) -> Option<OperationLink> {
        let external_id = external_id?;
        let fields: Vec<&str> = external_id.split(':').collect();
        let count = fields.len();
        match fields[0] {
            "reimb" if count == 3 && fields[2] == "surplus" => {
                Some(OperationLink::Surplus { reimbursement: fields[1].to_string() })
            }
            "reimb" if count == 4 && fields[2] == "shortfall" => {
                Some(OperationLink::Shortfall { reimbursement: fields[1].to_string(), part: fields[3].to_string() })
            }
            "sched" if count == 3 => Some(OperationLink::Scheduled {
                payment_id: Uuid::parse(fields[1])?,
                due: DateOnly::from_iso(fields[2])?,
            }),
            "sched" if count == 4 => {
                // A part paid before «Провести» wrote the rest: same due date, its own key.
                let payment_id = Uuid::parse(fields[1])?;
                let due = DateOnly::from_iso(fields[2])?;
                Uuid::parse(fields[3])?;
                Some(OperationLink::Scheduled { payment_id, due })
            }
            "reconcile" if count == 2 => Some(OperationLink::Reconciliation(Uuid::parse(fields[1])?)),
            "reconcile" if count == 3 => Some(OperationLink::ReconciledBalance {
                reconciliation: Uuid::parse(fields[1])?,
                balance: Uuid::parse(fields[2])?,
            }),
            "transfer" if count == 3 && fields[2] == "fee" => Some(OperationLink::TransferFee(Uuid::parse(fields[1])?)),
            "writeoff" if count == 3 && !fields[1].is_empty() && !fields[2].is_empty() => {
                Some(OperationLink::RemainderWriteOff { part: fields[1].to_string(), operation: fields[2].to_string() })
            }
            _ => None,
        }
    }

    /// The key of an operation that paid `due` in part (`sched:<payment>:<due>:<operation>`).
    pub fn scheduled_part_external_id(payment_id: Uuid, due: DateOnly, operation: Uuid) -> String {
        format!("{}:{}", OperationLink::Scheduled { payment_id, due }.external_id(), lower(operation))
    }

    pub fn external_id(&self) -> String {
        match self {
            OperationLink::Surplus { reimbursement } => format!("reimb:{reimbursement}:surplus"),
            OperationLink::Shortfall { reimbursement, part } => format!("reimb:{reimbursement}:shortfall:{part}"),
            OperationLink::Scheduled { payment_id, due } => format!("sched:{}:{}", lower(*payment_id), due.iso()),
            OperationLink::Reconciliation(id) => format!("reconcile:{}", lower(*id)),
            OperationLink::ReconciledBalance { reconciliation, balance } => {
                format!("reconcile:{}:{}", lower(*reconciliation), lower(*balance))
            }
            OperationLink::TransferFee(id) => format!("transfer:{}:fee", lower(*id)),
            OperationLink::RemainderWriteOff { part, operation } => format!("writeoff:{part}:{operation}"),
        }
    }

    /// A record the app wrote to keep the books right, not a movement of money: the surplus is
    /// inside the money returned, the shortfall left my pocket at the purchase, the difference
    /// of a count is inside that count, a remainder written off left at the purchase. A charge
    /// «Mark as paid» wrote is real spending, and the fee of a transfer is money the bank took.
    pub fn is_bookkeeping(&self) -> bool {
        match self {
            OperationLink::Surplus { .. }
            | OperationLink::Shortfall { .. }
            | OperationLink::Reconciliation(_)
            | OperationLink::ReconciledBalance { .. }
            | OperationLink::RemainderWriteOff { .. } => true,
            OperationLink::Scheduled { .. } | OperationLink::TransferFee(_) => false,
        }
    }
}
