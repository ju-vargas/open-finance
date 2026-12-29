//! Aggregate **Card**: cartão do usuário trazido do Open Finance.

use time::{Date, OffsetDateTime};

use crate::billing_cycle::BillingCycle;
use crate::card_bills::{CardBills, DatedBill, split};
use crate::error::IngestionError;
use crate::events::IngestionEvent;
use crate::text;
use crate::transaction::{MAX_DESCRIPTION_LEN, category_or_default};
use crate::{CardId, Money};

const MAX_NAME_LEN: usize = 100;

/// Uma transação pendente do cartão com data depois de hoje (PI1). Ainda não é
/// gasto: vira `Transaction` quando a data chega.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FutureInstallment {
    pub date: Date,
    /// Com o sinal do domínio: compra negativa (I4b).
    pub amount: Money,
    pub description: String,
    pub category: String,
}

impl FutureInstallment {
    /// Confere os textos como os de uma transação.
    pub fn new(
        date: Date,
        amount: Money,
        description: &str,
        category: &str,
    ) -> Result<Self, IngestionError> {
        Ok(Self {
            date,
            amount,
            description: text::clean(description, MAX_DESCRIPTION_LEN)?,
            category: category_or_default(category)?,
        })
    }
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BillingCycleSnapshot {
    pub closing_day: u8,
    pub due_day: u8,
}

/// O estado de um Card, só dados (P1).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardSnapshot {
    pub card_id: CardId,
    pub name: String,
    pub open_bill: Money,
    /// Linhas gravadas antes do PI1 vêm sem.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub future_installments: Vec<FutureInstallment>,
    /// Falta até o usuário informar as datas (BC5).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub billing_cycle: Option<BillingCycleSnapshot>,
    /// As faturas do último CardBillsUpdated (BC8).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub dated_bills: Vec<DatedBill>,
}

#[derive(Debug, Clone)]
pub struct Card {
    id: CardId,
    name: String,
    /// Fatura atual, ainda não paga (D11). Negativa se pagou a mais.
    open_bill: Money,
    future_installments: Vec<FutureInstallment>,
    billing_cycle: Option<BillingCycle>,
    dated_bills: Vec<DatedBill>,
    version: u64,
    events: Vec<IngestionEvent>,
}

impl Card {
    pub fn snapshot(&self) -> CardSnapshot {
        CardSnapshot {
            card_id: self.id.clone(),
            name: self.name.clone(),
            open_bill: self.open_bill,
            future_installments: self.future_installments.clone(),
            billing_cycle: self.billing_cycle.map(|c| BillingCycleSnapshot {
                closing_day: c.closing_day(),
                due_day: c.due_day(),
            }),
            dated_bills: self.dated_bills.clone(),
        }
    }

    /// Reconstrói pelas mesmas validações da busca, sem levantar evento.
    pub fn restore(s: CardSnapshot) -> Result<Self, IngestionError> {
        let mut card = Self::fetched(s.card_id, &s.name, s.open_bill, OffsetDateTime::UNIX_EPOCH)?;
        card.future_installments = s
            .future_installments
            .into_iter()
            .map(|i| FutureInstallment::new(i.date, i.amount, &i.description, &i.category))
            .collect::<Result<_, _>>()?;
        card.billing_cycle = s
            .billing_cycle
            .map(|c| BillingCycle::new(c.closing_day, c.due_day))
            .transpose()?;
        card.dated_bills = s.dated_bills;
        card.events.clear();
        Ok(card)
    }

    pub fn fetched(
        id: CardId,
        name: &str,
        open_bill: Money,
        now: OffsetDateTime,
    ) -> Result<Self, IngestionError> {
        let mut card = Self {
            id,
            name: text::required(name, MAX_NAME_LEN)?,
            open_bill,
            future_installments: Vec::new(),
            billing_cycle: None,
            dated_bills: Vec::new(),
            version: 0,
            events: Vec::new(),
        };
        card.emit(now);
        Ok(card)
    }

    /// Nova leitura da fonte. Só levanta CardFetched se algo mudou (I7).
    pub fn update_from_source(
        &mut self,
        name: &str,
        open_bill: Money,
        now: OffsetDateTime,
    ) -> Result<(), IngestionError> {
        if open_bill.currency() != self.open_bill.currency() {
            return Err(IngestionError::CurrencyMismatch);
        }
        let name = text::required(name, MAX_NAME_LEN)?;
        let changed = name != self.name || open_bill != self.open_bill;
        self.name = name;
        self.open_bill = open_bill;
        if changed {
            self.emit(now);
        }
        Ok(())
    }

    /// Troca a lista inteira pela da última leitura (PI1). Sem evento aqui:
    /// o que vence sai no `CardBillsUpdated` (BC8).
    pub fn replace_future_installments(&mut self, installments: Vec<FutureInstallment>) {
        self.future_installments = installments;
    }

    /// SetBillingCycle: as datas que o usuário informou (BC5). Sem evento
    /// aqui: o que vence sai no `CardBillsUpdated` (BC8).
    pub fn set_billing_cycle(&mut self, cycle: BillingCycle) {
        self.billing_cycle = Some(cycle);
    }

    pub fn billing_cycle(&self) -> Option<BillingCycle> {
        self.billing_cycle
    }

    /// As faturas em `today`, com as transações deste cartão desde o último
    /// fechamento. `None` sem as datas.
    pub fn bills(
        &self,
        transactions: &[(Date, Money)],
        today: Date,
    ) -> Result<Option<CardBills>, IngestionError> {
        self.billing_cycle
            .map(|cycle| {
                split(
                    cycle,
                    self.open_bill,
                    transactions,
                    &self.future_installments,
                    today,
                )
            })
            .transpose()
    }

    /// Publica as faturas com o vencimento, se mudaram (BC8). Sem as datas,
    /// nada muda.
    pub fn update_bills(
        &mut self,
        transactions: &[(Date, Money)],
        today: Date,
        now: OffsetDateTime,
    ) -> Result<(), IngestionError> {
        let Some(bills) = self.bills(transactions, today)? else {
            return Ok(());
        };
        let dated = bills.dated();
        if dated != self.dated_bills {
            self.dated_bills = dated.clone();
            self.events.push(IngestionEvent::CardBillsUpdated {
                card_id: self.id.clone(),
                occurred_on: now,
                bills: dated,
            });
        }
        Ok(())
    }

    /// A parcela está nas futuras, e o limite já conta com ela (BC10)?
    pub fn has_published_installment(&self, date: Date, amount: Money, description: &str) -> bool {
        !self.dated_bills.is_empty()
            && self
                .future_installments
                .iter()
                .any(|i| i.date == date && i.amount == amount && i.description == description)
    }

    fn emit(&mut self, now: OffsetDateTime) {
        self.events.push(IngestionEvent::CardFetched {
            card_id: self.id.clone(),
            occurred_on: now,
            name: self.name.clone(),
            open_bill: self.open_bill,
        });
    }

    pub fn card_id(&self) -> &CardId {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn open_bill(&self) -> Money {
        self.open_bill
    }

    pub fn future_installments(&self) -> &[FutureInstallment] {
        &self.future_installments
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Só os repositórios chamam, depois de gravar (concorrência otimista).
    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn take_events(&mut self) -> Vec<IngestionEvent> {
        std::mem::take(&mut self.events)
    }
}
