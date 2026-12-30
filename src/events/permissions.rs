use std::collections::HashMap;
use std::ops::RangeInclusive;

use serde::Deserialize;
use serde_json::value::RawValue;

use super::{InteractionContextIds, ReadyEvent, ServerSnapshot, snapshot};
use crate::Error;
use crate::commands::PermissionMask;
use crate::ids::MatadorId;

/// Missing evidence, not a refusal from Matador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PermissionGap {
    /// The gateway has no usable directory.
    Directory,
    /// The server was absent or ambiguous.
    Server,
    /// The channel was absent or not listed in this server.
    Channel,
    /// The subject ID was absent or contradictory.
    Identity,
    /// Membership or the subject's role list was hidden.
    Membership,
    /// A role definition or its bit mask was unavailable.
    Mask,
}

/// Literal unions of matching member and role overwrites, without a precedence rule.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ChannelBits {
    /// Bits explicitly allowed by at least one matching rule.
    pub allow: PermissionMask,
    /// Bits explicitly denied by at least one matching rule.
    pub deny: PermissionMask,
}

impl ChannelBits {
    /// Flags set on both sides by different rules.
    pub fn conflicts(self) -> PermissionMask {
        self.allow & self.deny
    }
}

/// Observations only. Neither position direction nor administrator bypass is assumed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RoleEvidence {
    /// Union of the subject's explicitly assigned roles.
    pub listed: PermissionMask,
    /// None if the server did not identify its owner.
    pub owner: Option<bool>,
    /// Minimum and maximum positions, absent for no roles or any missing position.
    pub positions: Option<RangeInclusive<i64>>,
    /// None if the channel's overwrite list was hidden.
    pub overwrites: Option<ChannelBits>,
}

/// Both projections come from one server snapshot. Never use them as authorization.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct InteractionRoles {
    /// The person from this interaction, not its target.
    pub actor: Result<RoleEvidence, PermissionGap>,
    /// The bot identified by READY, not the application owner.
    pub bot: Result<RoleEvidence, PermissionGap>,
}

pub(super) type Rules = HashMap<(bool, MatadorId), ChannelBits>;

#[derive(Deserialize)]
struct Rule {
    target: MatadorId,
    member: bool,
    allow: PermissionMask,
    deny: PermissionMask,
}

pub(super) fn rules(rows: Vec<&RawValue>) -> crate::Result<Rules> {
    let mut rules = Rules::new();
    for raw in rows {
        let Rule {
            target,
            member,
            allow,
            deny,
        } = snapshot::object(raw)?;
        let bits = ChannelBits { allow, deny };
        if !bits.conflicts().is_zero() || rules.insert((member, target), bits).is_some() {
            return Err(Error::InvalidInput("ambiguous channel overwrite"));
        }
    }
    Ok(rules)
}

impl ServerSnapshot {
    /// Direct flags for a listed role in one channel, without inheritance or precedence.
    /// Returns `None` for an unknown role, channel or rule list. A known list
    /// with no matching role yields zero flags, even if a member has the same ID.
    pub fn role_overwrite(&self, channel: &MatadorId, role: &MatadorId) -> Option<ChannelBits> {
        self.roles()?.get(role)?;
        Some(
            self.rules
                .get(channel)?
                .get(&(false, role.clone()))
                .copied()
                .unwrap_or_default(),
        )
    }

    /// Inspect one role's raw position without treating it as an authority level.
    pub fn role_position(&self, role: &MatadorId) -> Option<i64> {
        self.positions.get(role).copied()
    }

    /// Exact comparison of one channel's overwrite list with an expected set.
    /// False on a hidden list, extra or missing rules, duplicates in the
    /// expectation or any bit mismatch. Never an authorization decision.
    pub fn matches_channel_overwrites(
        &self,
        channel: &MatadorId,
        expected: &[crate::resources::Overwrite],
    ) -> bool {
        let Some(rules) = self.rules.get(channel) else {
            return false;
        };
        if rules.len() != expected.len() {
            return false;
        }
        let mut seen = std::collections::HashSet::new();
        for overwrite in expected {
            let key = (overwrite.member, overwrite.target.clone());
            if !seen.insert(key.clone()) {
                return false;
            }
            let Some(bits) = rules.get(&key) else {
                return false;
            };
            if bits.allow != overwrite.allow || bits.deny != overwrite.deny {
                return false;
            }
        }
        true
    }

    /// Look up only this server's channel and this member's explicitly listed roles.
    pub fn role_evidence(
        &self,
        user: &MatadorId,
        channel: &MatadorId,
    ) -> Result<RoleEvidence, PermissionGap> {
        if !self.channel_ids().is_some_and(|ids| ids.contains(channel)) {
            return Err(PermissionGap::Channel);
        }
        let roles = self.member_roles(user).ok_or(PermissionGap::Membership)?;
        let listed = self.listed_role_bits(user).ok_or(PermissionGap::Mask)?;
        let positions = roles.split_first().and_then(|(first, rest)| {
            let p = self.role_position(first)?;
            rest.iter().try_fold(p..=p, |range, id| {
                let p = self.role_position(id)?;
                Some((*range.start()).min(p)..=(*range.end()).max(p))
            })
        });
        let overwrites = self.rules.get(channel).map(|rules| {
            let mut bits = rules
                .get(&(true, user.clone()))
                .copied()
                .unwrap_or_default();
            for id in roles {
                if let Some(rule) = rules.get(&(false, id.clone())) {
                    bits.allow = bits.allow | rule.allow;
                    bits.deny = bits.deny | rule.deny;
                }
            }
            bits
        });
        Ok(RoleEvidence {
            listed,
            owner: self.owner.as_ref().map(|id| id == user),
            positions,
            overwrites,
        })
    }

    pub(super) fn interaction_roles(
        &self,
        ids: &InteractionContextIds,
        bot: Option<&MatadorId>,
    ) -> Result<InteractionRoles, PermissionGap> {
        let channel = ids.channel_id.as_ref().ok_or(PermissionGap::Channel)?;
        if !self.channel_ids().is_some_and(|set| set.contains(channel)) {
            return Err(PermissionGap::Channel);
        }
        let read = |user: Option<&MatadorId>| {
            self.role_evidence(user.ok_or(PermissionGap::Identity)?, channel)
        };
        Ok(InteractionRoles {
            actor: read(ids.person_id.as_ref()),
            bot: read(bot),
        })
    }
}

impl ReadyEvent {
    /// Inspect the caller and bot at READY time. Requires detailed snapshots.
    pub fn interaction_roles(
        &self,
        ids: &InteractionContextIds,
    ) -> Result<InteractionRoles, PermissionGap> {
        let server = ids.server_id.as_ref().ok_or(PermissionGap::Server)?;
        self.server(server)
            .ok_or(PermissionGap::Server)?
            .interaction_roles(ids, self.bot_id())
    }
}
