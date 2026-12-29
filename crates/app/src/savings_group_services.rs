//! Os grupos do banco para a tela: os nomes oferecidos, a criação, a
//! divisão e a atribuição dos movimentos (CX10).

use std::collections::BTreeMap;

use goals::{
    GroupMovementKind, Holder, PositionReading, RepositoryError, SavingsBoxId,
    SavingsBoxRepository, SavingsGroup, SavingsGroupId, SavingsGroupRepository,
};
use rust_decimal::Decimal;
use serde::Serialize;

use crate::app::{App, AppError, two_places};
use crate::clock::Clock;
use crate::goals_services::{SavingsBoxInput, storage};
use crate::months::CURRENCY;
use crate::reactions::MAX_ATTEMPTS;

/// Um nome de investimento que pode virar grupo. Sem `Debug`: valores.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct BankGroupOption {
    pub asset_name: String,
    pub positions: usize,
    pub total: String,
}

/// Quanto uma caixinha tem hoje no banco, como o usuário informa.
#[derive(Clone, Copy)]
pub struct GroupSplit<'a> {
    pub savings_box_id: &'a str,
    pub amount: Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum GroupMovementKindView {
    Application,
    Withdrawal,
}

/// Onde uma caixinha pode ficar no banco (NB2). Sem `Debug`: valores.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct BankPlaceView {
    pub asset_name: String,
    /// O "fora" de um investimento já ligado, ou o total de um que não é.
    pub available: String,
    pub linked: bool,
}

/// Como ficou a caixinha criada para o banco (NB4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum BoxPlacement {
    InBank,
    /// Criada, mas a ligação falhou: guarda o valor informado, à mão.
    Manual,
}

/// O sentido de um MoveGroupShare (MV1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareDirection {
    /// Do "fora" para a caixinha.
    ToBox,
    /// Da caixinha para o "fora".
    ToOutside,
}

/// Uma parte de um movimento dividido: a caixinha, ou o "fora" com `None`.
#[derive(Clone, Copy)]
pub struct GroupMovementPart<'a> {
    pub savings_box_id: Option<&'a str>,
    pub amount: Decimal,
}

/// Sem `Debug`: valores.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct GroupMovementView {
    pub number: u64,
    pub kind: GroupMovementKindView,
    pub amount: String,
    /// AAAA-MM-DD.
    pub date: String,
}

/// Sem `Debug`: valores e nomes.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct GroupShareView {
    pub savings_box_id: String,
    pub name: String,
    pub amount: String,
}

/// Sem `Debug`: valores.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct SavingsGroupView {
    pub id: String,
    /// O nome normalizado do investimento; sem aplicação hoje, o id (LN2).
    pub name: String,
    pub total: String,
    pub outside: String,
    pub shares: Vec<GroupShareView>,
    pub pending: Vec<GroupMovementView>,
}

/// Como o Goals compara os nomes (CX7): sem espaços nas pontas, em maiúsculas.
fn normalized(asset_name: &str) -> String {
    asset_name.trim().to_uppercase()
}

/// Dois nomes do mesmo grupo (LN1). Um nome inválido não é de nenhum.
fn same_investment(a: &str, b: &str) -> bool {
    matches!((SavingsGroup::id_for(a), SavingsGroup::id_for(b)), (Ok(a), Ok(b)) if a == b)
}

/// As aplicações de hoje em BRL, com saldo, como o Goals as lê.
struct Position {
    id: String,
    asset_name: String,
    value: goals::Money,
    applied: goals::Money,
}

impl<C: Clock> App<C> {
    fn bank_positions(&self) -> Result<Vec<Position>, AppError> {
        let positions = self
            .ingestion
            .all_positions()
            .map_err(|_| AppError::StorageUnavailable)?;
        Ok(positions
            .iter()
            .filter(|p| {
                p.value().currency().as_str() == CURRENCY && p.value().amount() > Decimal::ZERO
            })
            .filter_map(|p| {
                Some(Position {
                    id: p.investment_position_id().as_str().to_owned(),
                    asset_name: p.asset_name().to_owned(),
                    value: goals::Money::new(p.value().amount(), CURRENCY).ok()?,
                    applied: goals::Money::new(p.applied().amount(), CURRENCY).ok()?,
                })
            })
            .collect())
    }

    /// Os nomes de investimento com saldo que ainda não são grupo, do maior
    /// total para o menor.
    pub fn bank_group_options(&self) -> Result<Vec<BankGroupOption>, AppError> {
        let groups = SavingsGroupRepository::all(&*self.goals).map_err(storage)?;
        // Por id: o nome normalizado, quantas aplicações e o total.
        let mut by_id: BTreeMap<SavingsGroupId, (String, usize, Decimal)> = BTreeMap::new();
        for p in self.bank_positions()? {
            let Ok(id) = SavingsGroup::id_for(&p.asset_name) else {
                continue;
            };
            if groups.iter().any(|g| g.id() == &id && !g.is_removed()) {
                continue;
            }
            let entry = by_id
                .entry(id)
                .or_insert_with(|| (normalized(&p.asset_name), 0, Decimal::ZERO));
            entry.1 = entry.1.saturating_add(1);
            entry.2 = entry
                .2
                .checked_add(p.value.amount())
                .ok_or(AppError::StorageUnavailable)?;
        }
        let mut options: Vec<(String, usize, Decimal)> = by_id.into_values().collect();
        options.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
        Ok(options
            .into_iter()
            .map(|(asset_name, positions, total)| BankGroupOption {
                asset_name,
                positions,
                total: two_places(total),
            })
            .collect())
    }

    /// Os investimentos com dinheiro para uma caixinha: os já ligados, pelo
    /// "fora", e depois os outros, pelo total (NB2).
    pub fn bank_places(&self) -> Result<Vec<BankPlaceView>, AppError> {
        // Os livres antes dos grupos: um grupo criado entre as duas leituras
        // aparece nas duas, e na ordem contrária não apareceria em nenhuma.
        let options = self.bank_group_options()?;
        let groups = self.savings_groups()?;
        let free: Vec<BankPlaceView> = options
            .into_iter()
            .filter(|o| {
                !groups
                    .iter()
                    .any(|g| same_investment(&o.asset_name, &g.name))
            })
            .map(|o| BankPlaceView {
                asset_name: o.asset_name,
                available: o.total,
                linked: false,
            })
            .collect();
        let has_outside = |g: &SavingsGroupView| {
            g.outside
                .parse::<Decimal>()
                .is_ok_and(|v| v > Decimal::ZERO)
        };
        Ok(groups
            .into_iter()
            .filter(has_outside)
            .map(|g| BankPlaceView {
                asset_name: g.name,
                available: g.outside,
                linked: true,
            })
            .chain(free)
            .collect())
    }

    /// O investimento, se o valor cabe no que ele tem disponível (NB3).
    fn place_for(&self, asset_name: &str, amount: Decimal) -> Result<BankPlaceView, AppError> {
        self.bank_places()?
            .into_iter()
            .find(|p| same_investment(&p.asset_name, asset_name))
            .filter(|p| {
                amount > Decimal::ZERO && p.available.parse::<Decimal>().is_ok_and(|v| amount <= v)
            })
            .ok_or(AppError::InvalidSavingsGroup)
    }

    /// Cria a caixinha e a liga ao investimento, em duas gravações. Se a
    /// segunda falhar, a caixinha fica manual, com o valor informado (NB4).
    pub fn create_bank_savings_box(
        &self,
        id: &str,
        input: SavingsBoxInput<'_>,
        asset_name: &str,
        amount: Decimal,
    ) -> Result<BoxPlacement, AppError> {
        self.place_for(asset_name, amount)?;
        self.create_savings_box(id, input, amount)?;
        Ok(match self.link_savings_box(id, asset_name, amount) {
            Ok(()) => BoxPlacement::InBank,
            Err(_) => BoxPlacement::Manual,
        })
    }

    /// Liga uma caixinha manual ao investimento, com o valor que é dela hoje
    /// (NB3). Se outra chamada mudou o grupo no meio, relê e tenta de novo.
    pub fn link_savings_box(
        &self,
        savings_box_id: &str,
        asset_name: &str,
        amount: Decimal,
    ) -> Result<(), AppError> {
        let box_id = SavingsBoxId::new(savings_box_id).map_err(|_| AppError::UnknownSavingsBox)?;
        let id = SavingsGroup::id_for(asset_name).map_err(|_| AppError::InvalidSavingsGroup)?;
        let b = SavingsBoxRepository::by_id(&*self.goals, &box_id)
            .map_err(storage)?
            .ok_or(AppError::UnknownSavingsBox)?;
        if b.is_closed() || b.group().is_some() {
            return Err(AppError::InvalidSavingsGroup);
        }
        for _ in 0..MAX_ATTEMPTS {
            let place = self.place_for(asset_name, amount)?;
            if place.linked {
                return self.move_group_share(
                    id.as_str(),
                    savings_box_id,
                    amount,
                    ShareDirection::ToBox,
                );
            }
            let split = GroupSplit {
                savings_box_id,
                amount,
            };
            match self.create_savings_group(asset_name, &[split]) {
                // Outra chamada ligou o investimento antes.
                Err(AppError::DuplicateId) => {}
                other => return other,
            }
        }
        Err(AppError::StorageUnavailable)
    }

    /// CreateSavingsGroup (CX7, CX10): as aplicações de hoje com o nome, e
    /// quanto cada caixinha tem. As caixinhas precisam existir, estar abertas
    /// e não seguir outro grupo.
    pub fn create_savings_group(
        &self,
        asset_name: &str,
        splits: &[GroupSplit<'_>],
    ) -> Result<(), AppError> {
        let id = SavingsGroup::id_for(asset_name).map_err(|_| AppError::InvalidSavingsGroup)?;
        let mut checked = Vec::with_capacity(splits.len());
        for split in splits {
            let box_id =
                SavingsBoxId::new(split.savings_box_id).map_err(|_| AppError::UnknownSavingsBox)?;
            let b = SavingsBoxRepository::by_id(&*self.goals, &box_id)
                .map_err(storage)?
                .ok_or(AppError::UnknownSavingsBox)?;
            if b.is_closed() || b.group().is_some() {
                return Err(AppError::InvalidSavingsGroup);
            }
            let amount = goals::Money::new(split.amount, CURRENCY)
                .map_err(|_| AppError::InvalidSavingsGroup)?;
            checked.push((box_id, amount));
        }
        let positions = self.bank_positions()?;
        let readings: Vec<PositionReading<'_>> = positions
            .iter()
            .map(|p| PositionReading {
                position_id: &p.id,
                asset_name: &p.asset_name,
                value: p.value,
                applied: p.applied,
            })
            .collect();
        let now = self.clock.now();
        // Um nome desligado volta na mesma linha, com a versão lida (UG3).
        match SavingsGroupRepository::by_id(&*self.goals, &id).map_err(storage)? {
            Some(mut g) if g.is_removed() => {
                g.relink(&readings, &checked, now)
                    .map_err(|_| AppError::InvalidSavingsGroup)?;
                SavingsGroupRepository::save(&*self.goals, &mut g).map_err(storage)?;
            }
            Some(_) => return Err(AppError::DuplicateId),
            None => {
                let mut g = SavingsGroup::create(id, &readings, &checked, now)
                    .map_err(|_| AppError::InvalidSavingsGroup)?;
                SavingsGroupRepository::add(&*self.goals, &mut g).map_err(storage)?;
            }
        }
        self.dispatch();
        Ok(())
    }

    /// Os grupos, em ordem de nome, com as partes e os movimentos sem caixinha.
    pub fn savings_groups(&self) -> Result<Vec<SavingsGroupView>, AppError> {
        self.dispatch();
        let boxes = SavingsBoxRepository::all(&*self.goals).map_err(storage)?;
        let name = |id: &SavingsBoxId| {
            boxes
                .iter()
                .find(|b| b.id() == id)
                .map(|b| b.name().to_owned())
                .unwrap_or_default()
        };
        let positions = self.bank_positions()?;
        let group_name = |id: &SavingsGroupId| {
            positions
                .iter()
                .find(|p| SavingsGroup::id_for(&p.asset_name).is_ok_and(|p_id| &p_id == id))
                .map_or_else(|| id.as_str().to_owned(), |p| normalized(&p.asset_name))
        };
        Ok(SavingsGroupRepository::all(&*self.goals)
            .map_err(storage)?
            .iter()
            .filter(|g| !g.is_removed())
            .map(|g| SavingsGroupView {
                id: g.id().as_str().to_owned(),
                name: group_name(g.id()),
                total: two_places(g.total().amount()),
                outside: two_places(g.outside().amount()),
                shares: g
                    .shares()
                    .iter()
                    .map(|s| GroupShareView {
                        savings_box_id: s.savings_box_id.as_str().to_owned(),
                        name: name(&s.savings_box_id),
                        amount: two_places(s.amount.amount()),
                    })
                    .collect(),
                pending: g
                    .pending()
                    .iter()
                    .map(|m| GroupMovementView {
                        number: m.number,
                        kind: match m.kind {
                            GroupMovementKind::Application => GroupMovementKindView::Application,
                            GroupMovementKind::Withdrawal => GroupMovementKindView::Withdrawal,
                        },
                        amount: two_places(m.amount.amount()),
                        date: m.date.to_string(),
                    })
                    .collect(),
            })
            .collect())
    }

    /// RemoveSavingsGroup (UG1): desliga o grupo e entrega os eventos, para
    /// as caixinhas se soltarem (UG2). Desligar de novo não faz nada.
    pub fn remove_savings_group(&self, group_id: &str) -> Result<(), AppError> {
        let id = SavingsGroupId::new(group_id).map_err(|_| AppError::UnknownSavingsGroup)?;
        let now = self.clock.now();
        for _ in 0..MAX_ATTEMPTS {
            let mut g = SavingsGroupRepository::by_id(&*self.goals, &id)
                .map_err(storage)?
                .ok_or(AppError::UnknownSavingsGroup)?;
            if g.is_removed() {
                return Ok(());
            }
            g.remove(now).map_err(|_| AppError::StorageUnavailable)?;
            match SavingsGroupRepository::save(&*self.goals, &mut g) {
                Ok(()) => {
                    self.dispatch();
                    return Ok(());
                }
                Err(RepositoryError::Conflict) => {}
                Err(e) => return Err(storage(e)),
            }
        }
        Err(AppError::StorageUnavailable)
    }

    /// MoveGroupShare (MV1, MV3): move o valor entre o "fora" e a caixinha e
    /// entrega os eventos. Se o grupo recusar, ou a caixinha não ficar com a
    /// parte, avisa que foi recusado.
    pub fn move_group_share(
        &self,
        group_id: &str,
        savings_box_id: &str,
        amount: Decimal,
        direction: ShareDirection,
    ) -> Result<(), AppError> {
        let id = SavingsGroupId::new(group_id).map_err(|_| AppError::UnknownSavingsGroup)?;
        let box_holder = self.holder(Some(savings_box_id))?;
        let (from, to) = match direction {
            ShareDirection::ToBox => (Holder::Outside, box_holder.clone()),
            ShareDirection::ToOutside => (box_holder.clone(), Holder::Outside),
        };
        let amount = goals::Money::new(amount, CURRENCY).map_err(|_| AppError::ShareMoveRefused)?;
        let now = self.clock.now();
        let mut saved = false;
        for _ in 0..MAX_ATTEMPTS {
            let mut g = SavingsGroupRepository::by_id(&*self.goals, &id)
                .map_err(storage)?
                .filter(|g| !g.is_removed())
                .ok_or(AppError::UnknownSavingsGroup)?;
            g.move_share(&from, &to, amount, now)
                .map_err(|_| AppError::ShareMoveRefused)?;
            match SavingsGroupRepository::save(&*self.goals, &mut g) {
                Ok(()) => {
                    saved = true;
                    break;
                }
                Err(RepositoryError::Conflict) => {}
                Err(e) => return Err(storage(e)),
            }
        }
        if !saved {
            return Err(AppError::StorageUnavailable);
        }
        self.dispatch();
        if direction == ShareDirection::ToBox {
            let g = SavingsGroupRepository::by_id(&*self.goals, &id)
                .map_err(storage)?
                .ok_or(AppError::UnknownSavingsGroup)?;
            let Holder::Box(box_id) = &box_holder else {
                return Err(AppError::ShareMoveRefused);
            };
            if !g.shares().iter().any(|s| &s.savings_box_id == box_id) {
                return Err(AppError::ShareMoveRefused);
            }
        }
        Ok(())
    }

    fn holder(&self, savings_box_id: Option<&str>) -> Result<Holder, AppError> {
        let Some(b) = savings_box_id else {
            return Ok(Holder::Outside);
        };
        let box_id = SavingsBoxId::new(b).map_err(|_| AppError::UnknownSavingsBox)?;
        SavingsBoxRepository::by_id(&*self.goals, &box_id)
            .map_err(storage)?
            .ok_or(AppError::UnknownSavingsBox)?;
        Ok(Holder::Box(box_id))
    }

    /// AssignGroupMovement (CX7): a caixinha, ou o "fora" com `None`. Se a
    /// caixinha recusar e o movimento voltar, avisa que foi recusado.
    pub fn assign_group_movement(
        &self,
        group_id: &str,
        number: u64,
        savings_box_id: Option<&str>,
    ) -> Result<(), AppError> {
        let holder = self.holder(savings_box_id)?;
        let now = self.clock.now();
        self.change_group_and_check(group_id, |g| {
            g.assign(number, holder.clone(), now)?;
            Ok(vec![number])
        })
    }

    /// SplitGroupMovement e AssignGroupMovement (CX11): divide o movimento e
    /// atribui cada parte, na mesma gravação do grupo. Se o grupo recusa uma
    /// parte, nada muda; se a caixinha a recusa depois, só essa parte volta.
    pub fn split_group_movement(
        &self,
        group_id: &str,
        number: u64,
        parts: &[GroupMovementPart<'_>],
    ) -> Result<(), AppError> {
        let mut holders = Vec::with_capacity(parts.len());
        let mut amounts = Vec::with_capacity(parts.len());
        for p in parts {
            holders.push(self.holder(p.savings_box_id)?);
            amounts.push(
                goals::Money::new(p.amount, CURRENCY)
                    .map_err(|_| AppError::GroupMovementRefused)?,
            );
        }
        let now = self.clock.now();
        self.change_group_and_check(group_id, |g| {
            let numbers = g.split(number, &amounts, now)?;
            for (n, holder) in numbers.iter().zip(&holders) {
                g.assign(*n, holder.clone(), now)?;
            }
            Ok(numbers)
        })
    }

    /// Aplica o comando ao grupo e grava; num conflito, relê e refaz. Depois
    /// entrega os eventos e avisa se algum movimento voltou sem caixinha.
    fn change_group_and_check(
        &self,
        group_id: &str,
        command: impl Fn(&mut SavingsGroup) -> Result<Vec<u64>, goals::GoalsError>,
    ) -> Result<(), AppError> {
        let id = SavingsGroupId::new(group_id).map_err(|_| AppError::UnknownSavingsGroup)?;
        let mut saved = None;
        for _ in 0..MAX_ATTEMPTS {
            let mut g = SavingsGroupRepository::by_id(&*self.goals, &id)
                .map_err(storage)?
                .ok_or(AppError::UnknownSavingsGroup)?;
            let numbers = command(&mut g).map_err(|e| match e {
                goals::GoalsError::GroupRemoved => AppError::UnknownSavingsGroup,
                _ => AppError::GroupMovementRefused,
            })?;
            match SavingsGroupRepository::save(&*self.goals, &mut g) {
                Ok(()) => {
                    saved = Some(numbers);
                    break;
                }
                Err(RepositoryError::Conflict) => {}
                Err(e) => return Err(storage(e)),
            }
        }
        let numbers = saved.ok_or(AppError::StorageUnavailable)?;
        self.dispatch();
        let g = SavingsGroupRepository::by_id(&*self.goals, &id)
            .map_err(storage)?
            .ok_or(AppError::UnknownSavingsGroup)?;
        if g.pending().iter().any(|m| numbers.contains(&m.number)) {
            return Err(AppError::GroupMovementRefused);
        }
        Ok(())
    }
}
