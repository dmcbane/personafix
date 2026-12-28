//! The numbers of one weapon.

use serde_json::Value;

use super::{
    Held, RangeLine, Recoil, UNARMED, User, WeaponStats, ammo,
    damage::{self, away_from_zero},
    skill::{self, WeaponSkill},
};
use crate::engine::{effects::EffectKind as K, expr, pools::SkillPool};
use crate::model::rule_table::Rule;
use crate::model::said::{Said, k, name, word};
use crate::model::{character::CharacterBase, edition::Edition, items::OwnedItem};
use crate::say;

/// Skills SR4's smartlinks help with.
const SMART_SKILLS: [&str; 5] = [
    "Automatics",
    "Exotic Ranged Weapon",
    "Heavy Weapons",
    "Longarms",
    "Pistols",
];

const UNARMED_SKILL: &str = "Unarmed Combat";

/// Text of a field of a bonus.
fn text<'a>(bonus: &'a Value, field: &str) -> &'a str {
    bonus
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
}

/// A weapon with everything that counts for it.
struct Weapon<'a> {
    user: &'a User<'a>,
    item: &'a OwnedItem,
    holder: Option<&'a OwnedItem>,
    /// Accessories and mods in use.
    parts: Vec<&'a OwnedItem>,
    /// From ammunition, and the weapon's own wireless bonus, with ratings.
    bonuses: Vec<(&'a Value, f64)>,
    skill: Option<WeaponSkill>,
    thrown: bool,
    /// Attributes to use it with.
    vars: Vec<(&'static str, f64)>,
    strength: i32,
    agility: Option<i32>,
    problems: Vec<Said>,
}

/// Dice that the worse hand costs (SR4A p. 150, 158; SR5 core p. 178).
const OFF_HAND: i32 = 2;

impl User<'_> {
    fn ambidextrous(&self) -> bool {
        // SR4's data only has the name of the quality.
        let by_name = |c: &CharacterBase| c.qualities.iter().any(|q| q.name == "Ambidextrous");
        self.c.effects.iter().any(|e| e.kind == K::Ambidextrous)
            || (self.edition() == Edition::SR4 && by_name(&self.c.base))
    }

    pub(super) fn stats(&self, held: &Held) -> WeaponStats {
        let (item, edition) = (&held.item, self.edition());
        let mut out = WeaponStats {
            id: item.id.clone(),
            name: item.title(),
            category: item.field("category").to_string(),
            holder: held
                .holder
                .as_ref()
                .map(|h| h.name.clone())
                .unwrap_or_default(),
            ..Default::default()
        };
        if !item.field("missing").is_empty() {
            out.problems = vec![say!("it isn't in the game data")];
            return out;
        }
        let parts = item.children.iter();
        let parts = parts.filter(|p| p.kind != "weapons/weapons" && p.equipped);
        let parts: Vec<_> = parts.filter(|p| p.file() == "weapons").collect();
        let mut loadable = ammo::loadable(&self.c.base.items, item, edition, self.facts);
        if self.c.base.weapons.iter().any(|w| w.id == item.id) {
            loadable.clear(); // it isn't an item, so it can't be changed
        }
        let loaded = loadable.iter().find(|a| a.id == item.loaded);
        let mut bonuses = loaded.map_or(vec![], |a| ammo::bonuses(a, item, edition));
        if item.wireless {
            let own = item.data.get("wirelessweaponbonus");
            bonuses.extend(own.filter(|b| b.is_object()).map(|b| (b, 0.0)));
        }
        let skill = skill::of(item, edition);
        let thrown = item.field("category") == "Throwing Weapons"
            || skill.as_ref().is_some_and(|s| s.name == "Throwing Weapons");
        // Other weapons are held with whatever arm there is.
        let implanted = match edition {
            Edition::SR4 => item.field("category").starts_with("Cyberware"),
            _ => item.field("cyberware") == "True",
        };
        let limb = held.limb.filter(|_| implanted);
        let strength = limb.map_or(self.attribute("STR"), |l| l.0);
        let codes = [
            "BOD", "AGI", "REA", "CHA", "INT", "LOG", "WIL", "MAG", "RES",
        ];
        let vars = codes.map(|code| (code, f64::from(self.attribute(code))));
        let mut weapon = Weapon {
            user: self,
            item,
            holder: held.holder.as_ref(),
            parts,
            bonuses,
            skill,
            thrown,
            vars: vars.to_vec(),
            strength,
            agility: limb.map(|l| l.1).filter(|_| edition != Edition::SR4),
            problems: vec![],
        };
        weapon.vars.push(("Rating", f64::from(item.rating)));

        let part = |p: &&OwnedItem| p.label();
        out.parts = weapon.parts.iter().map(part).collect();
        out.damage = weapon.damage();
        out.ap = weapon.penetration();
        out.accuracy = weapon.accuracy();
        out.reach = weapon.melee().then(|| weapon.reach());
        out.modes = weapon.modes();
        let shoots = item.field("type") != "Melee" && !weapon.thrown;
        out.recoil = shoots.then(|| weapon.recoil());
        out.ammo = weapon.capacity();
        out.ranges = weapon.ranges();
        out.conceal = weapon.conceal();
        let owned = &self.c.base.items;
        let in_hand = !implanted
            && !weapon.unarmed()
            && !weapon.ordnance()
            && owned
                .iter()
                .any(|i| i.id == item.id && i.kind == "weapons/weapons")
            && !self.ambidextrous();
        out.off_hand = in_hand.then(|| item.field("offhand") == "True");
        match weapon.skill.clone() {
            Some(skill) => {
                out.skill = skill.full_name();
                (out.pool, out.specialization) = weapon.pool(&skill);
                if out.off_hand == Some(true) {
                    out.pool = out.pool.map(|dice| (dice - OFF_HAND).max(0));
                }
            }
            None if weapon.ordnance() => {}
            None => weapon.problems.push(say!(
                "no skill is known for {category}",
                category = name("weapons/categories", &out.category)
            )),
        }
        out.loaded = loaded.map(|a| a.id.clone()).unwrap_or_default();
        out.loadable = loadable.into_iter().map(ammo::listed).collect();
        out.problems = weapon.problems;
        out
    }
}

/// Bonuses of parts count once for each group, the best of it.
fn grouped(entries: Vec<(&str, i32)>) -> i32 {
    let mut best: Vec<(&str, i32)> = vec![];
    let mut sum = 0;
    for (group, value) in entries {
        if group.is_empty() || group == "0" {
            sum += value;
        } else if let Some(entry) = best.iter_mut().find(|e| e.0 == group) {
            entry.1 = entry.1.max(value);
        } else {
            best.push((group, value));
        }
    }
    sum + best.iter().map(|e| e.1).sum::<i32>()
}

impl Weapon<'_> {
    fn sr4(&self) -> bool {
        self.user.edition() == Edition::SR4
    }

    /// Rounds and charges, which go off where something else puts them.
    fn ordnance(&self) -> bool {
        self.item.field("category") == "Gear"
    }

    fn unarmed(&self) -> bool {
        self.item.name == UNARMED
    }

    fn melee(&self) -> bool {
        self.item.field("type") == "Melee" && !self.thrown
    }

    fn problem(&mut self, what: &str, problem: Said) {
        let name = word(what);
        self.problems.push(say!("{name}: {problem}", name, problem));
    }

    /// A formula's value. One that can't be worked out is noted and counts as 0.
    fn number(&mut self, what: &str, formula: &str, rating: f64) -> i32 {
        // "-" is none.
        if matches!(formula, "" | "-") {
            return 0;
        }
        let strength = f64::from(self.strength);
        let mut vars = vec![("Rating", rating), ("STR", strength)];
        vars.extend(self.vars.iter().filter(|v| v.0 != "Rating"));
        match expr::evaluate(formula, vars.as_slice()) {
            Ok(value) => away_from_zero(value),
            Err(e) => {
                self.problem(what, e.said());
                0
            }
        }
    }

    /// Adds up a field of the parts and of the ammunition.
    fn added(&mut self, field: &str) -> i32 {
        let of_parts = self.parts.iter().map(|p| (p.field(field), p.rating.into()));
        let of_ammo = self.bonuses.iter().map(|(b, r)| (text(b, field), *r));
        let all: Vec<(String, f64)> = of_parts
            .chain(of_ammo)
            .map(|(formula, rating)| (formula.to_string(), rating))
            .collect();
        let numbers = all.iter().map(|(f, rating)| self.number(field, f, *rating));
        numbers.sum()
    }

    /// What replaces a field of the weapon, if anything does.
    fn replaced(&self, field: &str) -> Option<String> {
        let of_parts = self.parts.iter().map(|p| p.field(field));
        let of_ammo = self.bonuses.iter().map(|(b, _)| text(b, field));
        let found = of_parts.chain(of_ammo).rfind(|t| !t.is_empty());
        found.map(str::to_string)
    }

    /// Strength for damage and distance; thrown weapons have bonuses of their own.
    fn throwing(&self, kinds: &[K]) -> f64 {
        let more = kinds.iter().map(|kind| self.user.sum(*kind, |_| true));
        let more = if self.thrown { more.sum() } else { 0 };
        f64::from(self.strength + more)
    }

    /// Bonuses to damage for this kind of weapon.
    fn damage_for_kind(&self) -> i32 {
        let category = self.item.field("category");
        let plain = category.strip_prefix("Cyberware ").unwrap_or(category);
        let sum = |names: &[&str]| self.user.sum(K::WeaponDamage, |n| names.contains(&n));
        if self.sr4() {
            // As Chummer has it, one that fits both the category and the skill counts twice.
            let by_skill = match self.item.field("useskill") {
                "" => 0,
                _ if plain != category => sum(&[plain]),
                skill => sum(&[skill]),
            };
            return sum(&[category, plain]) + by_skill;
        }
        let category = if category == "Unarmed" {
            "Unarmed Combat"
        } else {
            category
        };
        let skill = self.skill.as_ref().map_or("", |s| s.name.as_str());
        sum(&[category, plain, skill])
    }

    fn damage(&mut self) -> String {
        let own = self.item.field("damage").to_string();
        let mut vars = self.vars.clone();
        vars.push(("STR", self.throwing(&[K::ThrowStrength])));
        let replaced = self.replaced("damagereplace");
        let code = replaced.as_deref().unwrap_or(&own);
        let Some(mut damage) = damage::read(code, vars.as_slice()) else {
            return code.to_string();
        };
        if replaced.is_none() {
            damage.amount += f64::from(self.damage_for_kind());
            if self.unarmed() {
                damage.amount += f64::from(self.user.sum(K::UnarmedDamage, |_| true));
                if self.user.has(K::UnarmedPhysical) {
                    damage.kind = damage.kind.replace('S', "P");
                }
            }
            let rules = self.user.c.base.rules();
            let fists = self.skill.as_ref().is_some_and(|s| s.name == UNARMED_SKILL);
            if fists && !self.unarmed() && rules.on(Rule::UnarmedForWeapons) {
                damage.amount += f64::from(self.user.sum(K::UnarmedDamage, |_| true));
            }
            damage.amount += f64::from(rules.get(Rule::MoreDamage));
            damage.amount += f64::from(self.added("dvbonus"));
        }
        let of_parts = self.parts.iter().map(|p| {
            let field = |f: &str| p.field(f).to_string();
            (field("damage"), field("damagetype"), f64::from(p.rating))
        });
        let of_ammo = self.bonuses.iter().map(|(b, rating)| {
            let field = |f: &str| text(b, f).to_string();
            (field("damage"), field("damagetype"), *rating)
        });
        let changes: Vec<_> = of_parts.chain(of_ammo).collect();
        for (amount, kind, rating) in changes {
            if !amount.is_empty()
                && replaced.is_none()
                && let Err(e) = damage.add(&amount, rating)
            {
                self.problem(k("damage"), e);
            }
            if !kind.is_empty() {
                damage.change_kind(&kind);
            }
        }
        if self.item.name == "Unarmed Attack (Smashing Blow)" {
            damage.amount = f64::from(away_from_zero(damage.amount) * 2);
        }
        damage.to_string()
    }

    fn penetration(&mut self) -> String {
        let own = self.item.field("ap").to_string();
        let ap = self.replaced("apreplace").unwrap_or(own);
        let mut vars = self.vars.clone();
        vars.push(("STR", f64::from(self.strength)));
        let base = match ap.as_str() {
            "" | "-" => 0.0,
            // "-half" and "-4//-10" are left as they are.
            _ => match expr::evaluate(&ap, vars.as_slice()) {
                Ok(value) => value,
                Err(_) => return ap,
            },
        };
        let fists = self.unarmed() || (self.sr4() && self.item.field("category") == "Cyberware");
        let mut more = self.added(k("ap")) + self.added("apbonus");
        if fists {
            more += self.user.sum(K::UnarmedPenetration, |_| true);
        }
        match away_from_zero(base) + more {
            0 => "-".to_string(),
            total => format!("{total:+}"),
        }
    }

    fn accuracy(&mut self) -> String {
        if self.sr4() {
            return String::new();
        }
        let own = self.item.field("accuracy").to_string();
        let accuracy = self.replaced("accuracyreplace").unwrap_or(own);
        if accuracy.is_empty() {
            return accuracy;
        }
        let limits = &self.user.c.pools.limits;
        let physical = limits.iter().find(|l| l.name == "Physical");
        let mut vars = self.vars.clone();
        vars.push(("STR", f64::from(self.strength)));
        vars.push(("Physical", physical.map_or(0.0, |l| l.value.into())));
        let Ok(base) = expr::evaluate(&accuracy, vars.as_slice()) else {
            return accuracy; // "Missile"
        };
        // Only the best way of aiming counts.
        let aims = |p: &OwnedItem| p.name.starts_with("Smartgun") || p.name.contains("Sight");
        let mut entries: Vec<(&str, String, f64)> = vec![];
        for p in self.parts.iter().chain(&self.shared_smartgun()) {
            let group = if aims(p) { "aim" } else { "" };
            entries.push((group, p.field("accuracy").to_string(), p.rating.into()));
        }
        let of_ammo = self.bonuses.iter();
        entries.extend(of_ammo.map(|(b, r)| ("", text(b, "accuracy").to_string(), *r)));
        let entries = entries
            .into_iter()
            .map(|(group, formula, rating)| (group, self.number(k("accuracy"), &formula, rating)));
        let mut total = away_from_zero(base) + grouped(entries.collect());
        let name = &self.item.name;
        let skill = self.skill.as_ref().map_or("", |s| s.name.as_str());
        total += self.user.sum(K::SkillAccuracy, |n| n == skill || n == name);
        total += self
            .user
            .sum(K::WeaponAccuracy, |n| match n.strip_prefix("[contains]") {
                Some(part) => name.contains(part),
                None => n == name,
            });
        total.max(0).to_string()
    }

    /// The smartgun system of the weapon that a built-in one is part of.
    fn shared_smartgun(&self) -> Vec<&OwnedItem> {
        let same =
            |h: &&OwnedItem| self.item.included && h.field("type") == self.item.field("type");
        let parts = self.holder.filter(same).map_or(&[][..], |h| &h.children);
        let smart = |p: &&OwnedItem| {
            p.included && p.equipped && p.wireless && p.name.starts_with("Smartgun")
        };
        parts.iter().filter(smart).collect()
    }

    fn reach(&mut self) -> i32 {
        let own = self.item.field("reach").to_string();
        let name = &self.item.name;
        let mut more = self.user.sum(K::Reach, |n| n.is_empty() || n == name);
        if self.unarmed() {
            more += self.user.sum(K::UnarmedReach, |_| true);
        }
        self.number(k("reach"), &own, 0.0) + self.added("reach") + more
    }

    fn modes(&self) -> String {
        let own = self.replaced("modereplace");
        let own = own.unwrap_or(self.item.field("mode").to_string());
        let parts = self.parts.iter();
        let more = parts.flat_map(|p| [p.field("addmode"), p.field("firemode")]);
        let more = more.chain(self.bonuses.iter().map(|(b, _)| text(b, "firemode")));
        let all: Vec<&str> = std::iter::once(own.as_str())
            .chain(more)
            .flat_map(|m| m.split('/'))
            .collect();
        let known = ["SS", "SA", "BF", "FA", "Special"];
        let known = known.into_iter().filter(|m| all.contains(m));
        known.collect::<Vec<_>>().join("/")
    }

    fn recoil(&mut self) -> Recoil {
        let own = self.item.field("rc").to_string();
        // "(1)" is only for when it is deployed.
        let read = |text: &str| match text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
            Some(inner) => (inner.to_string(), true),
            None => (text.to_string(), false),
        };
        let mut entries: Vec<(&str, String, bool, f64)> = vec![];
        for p in self.parts.clone() {
            let (rc, folded) = read(p.field("rc"));
            let folded = folded || p.field("rcdeployable") == "True";
            entries.push((p.field("rcgroup"), rc, folded, p.rating.into()));
        }
        for (bonus, rating) in self.bonuses.clone() {
            entries.push(("", text(bonus, "rc").to_string(), false, rating));
        }
        let rules = self.user.c.base.rules();
        let by_kind = rules.on(Rule::RecoilGroups);
        if !by_kind {
            for entry in &mut entries {
                entry.0 = "";
            }
        }
        let has = |name: &str| self.parts.iter().any(|p| p.name.contains(name));
        if self.sr4() && by_kind && has("Foregrip") && has("Sling") {
            // In the same group, but they work together.
            entries.push(("1", "2".to_string(), false, 0.0));
        }
        let (own, own_folded) = read(&own);
        let base = self.number(k("recoil"), &own, 0.0);
        let mut normal = vec![];
        let mut deployed = vec![];
        for (group, rc, folded, rating) in entries {
            let rc = self.number(k("recoil"), &rc, rating);
            deployed.push((group, rc));
            if !folded {
                normal.push((group, rc));
            }
        }
        let mut out = Recoil {
            normal: grouped(normal) + if own_folded { 0 } else { base },
            deployed: grouped(deployed) + base,
        };
        if rules.on(Rule::StrengthRecoil) {
            let strong = ((self.strength - 2) / 4).clamp(0, 4);
            out.normal += strong;
            out.deployed += strong;
        }
        if !self.sr4() {
            let body = 1 + away_from_zero(self.throwing(&[K::ThrowStrength]) / 3.0);
            out.normal += body;
            out.deployed += body;
        }
        out
    }

    fn capacity(&mut self) -> String {
        let own = self.item.field("ammo").to_string();
        let mut text = self.replaced("ammoreplace").unwrap_or(own);
        if matches!(text.as_str(), "0" | "-") {
            return String::new();
        }
        let percent = self.added("ammobonus");
        let fitted = self.sr4() && self.holder.is_some() && !self.item.included;
        text = ammo::scale(&text, |rounds| {
            let rounds = if fitted { rounds / 2 } else { rounds };
            rounds + away_from_zero(f64::from(rounds * percent) / 100.0)
        });
        for part in self.parts.clone() {
            // "* 3 div 4" or "+(Weapon * 0.5)", to go after the number.
            let change = part.field("modifyammocapacity");
            if change.is_empty() {
                continue;
            }
            let after = |rounds: i32| {
                let vars = [
                    ("Weapon", f64::from(rounds)),
                    ("Rating", part.rating.into()),
                ];
                expr::evaluate(&format!("{rounds} {change}"), &vars)
            };
            if let Err(e) = after(1) {
                self.problem(k("ammunition"), e.said());
                continue;
            }
            text = ammo::scale(&text, |rounds| after(rounds).map_or(rounds, away_from_zero));
        }
        let more = |p: &&OwnedItem| p.name.starts_with("Additional Clip") && !p.included;
        if self.sr4() && self.parts.iter().any(more) {
            text = match text.contains("2x") {
                true => text.replace("2x", "3x"),
                false => format!("2x{text}"),
            };
        }
        text
    }

    fn conceal(&mut self) -> i32 {
        let own = self.item.field("conceal").to_string();
        let mut total = self.number(k("concealability"), &own, 0.0) + self.added("conceal");
        if self.sr4() {
            let fitted = self.item.children.iter();
            let fitted = fitted.filter(|c| c.kind == "weapons/weapons" && c.equipped);
            total += 4 * fitted.count() as i32;
        }
        total + self.user.sum(K::Concealability, |_| true)
    }

    fn ranges(&mut self) -> Vec<RangeLine> {
        // Weapons from before items don't say, and those for close combat have none.
        let own = self.item.field("range");
        let shoots = self.item.field("type") == "Ranged" || self.thrown;
        if !shoots || (own.is_empty() && self.ordnance()) {
            return vec![];
        }
        let replaced = self.replaced("replacerange");
        let replaced = replaced.or_else(|| self.replaced("userange"));
        let main = match (&replaced, own) {
            (Some(name), _) => name.clone(),
            (None, "") => match self.item.field("category") {
                // One rifle has its category under another name than the table.
                "Sporting Rifles" if self.sr4() => "Sports Rifles",
                category => category,
            }
            .to_string(),
            (None, own) => own.to_string(),
        };
        let alternate = self.item.field("alternaterange").to_string();
        let mut names = vec![main];
        if !alternate.is_empty() && replaced.is_none() {
            names.push(alternate);
        }
        names.iter().filter_map(|name| self.range(name)).collect()
    }

    fn range(&mut self, name: &str) -> Option<RangeLine> {
        let Some(table) = self.user.facts.ranges.get(name) else {
            self.problems.push(say!(
                "the game data has no ranges for {name}",
                name = self::name("ranges/ranges", name)
            ));
            return None;
        };
        let multiply = match self.item.data.pointer("/range/@multiply") {
            Some(times) => times.as_str().unwrap_or(""),
            None => self.item.field("rangemultiply"),
        };
        let multiply: f64 = match multiply {
            "" => 1.0,
            times => times.parse().unwrap_or_else(|_| {
                self.problems
                    .push(say!("ranges are multiplied by '{times}'", times));
                1.0
            }),
        };
        let percent = 100 + self.added("rangebonus");
        let kinds: &[K] = match self.sr4() {
            true => &[K::ThrowRange],
            false => &[K::ThrowStrength, K::ThrowRange],
        };
        let mut vars = self.vars.clone();
        vars.push(("STR", self.throwing(kinds)));
        let mut ends = vec![];
        for band in ["min", "short", "medium", "long", "extreme"] {
            match expr::evaluate(text(table, band), vars.as_slice()) {
                Ok(end) if end < 0.0 => ends.push(-1),
                Ok(end) => {
                    // Arsenal p. 19: half the range is rounded up.
                    let end = match self.sr4() {
                        true => (end.floor() * multiply).ceil(),
                        false => (end.floor() * multiply).floor(),
                    } * f64::from(percent)
                        / 100.0;
                    ends.push(away_from_zero(end));
                }
                Err(e) => {
                    self.problem(k("ranges"), e.said());
                    return None;
                }
            }
        }
        let bands = ends.windows(2).enumerate().map(|(i, w)| match w {
            [_, -1] => String::new(),
            [from, to] => format!("{}-{to}", if i == 0 { *from } else { from + 1 }),
            _ => String::new(),
        });
        Some(RangeLine {
            name: name.to_string(),
            bands: bands.collect(),
        })
    }

    /// Dice for a smartgun system used with a smartlink.
    fn smartlink(&self, skill: &str) -> i32 {
        let smart = |p: &&&OwnedItem| p.name.starts_with("Smartgun");
        let works = if self.sr4() {
            SMART_SKILLS.contains(&skill)
                && self
                    .parts
                    .iter()
                    .any(|p| p.name.starts_with("Smartgun System"))
        } else {
            let own = self.parts.iter().filter(smart).any(|p| p.wireless);
            self.item.wireless && (own || !self.shared_smartgun().is_empty())
        };
        match works {
            true => self.user.sum(K::Smartlink, |_| true),
            false => 0,
        }
    }

    /// The dice pool, and the specialization in it.
    fn pool(&mut self, skill: &WeaponSkill) -> (Option<i32>, String) {
        let full = skill.full_name();
        let same = |s: &&SkillPool| !s.knowledge && s.name.eq_ignore_ascii_case(&full);
        let Some(known) = self.user.c.pools.skills.iter().find(same) else {
            return (None, String::new());
        };
        // Not below 0 only once everything is counted.
        let Some(mut pool) = known.rolled_with(self.user.c, &known.attribute) else {
            return (None, String::new());
        };
        if let Some(agility) = self.agility.filter(|_| known.attribute == "AGI") {
            pool += agility - self.user.attribute("AGI");
        }
        let smartlink = self.smartlink(&skill.name);
        pool += smartlink;
        if smartlink > 0 {
            pool += self.added("smartlinkpool");
        }
        pool += self.added("dicepool") + self.added("pool");
        let (name, category) = (&self.item.name, self.item.field("category"));
        pool += self
            .user
            .sum(K::WeaponDice, |n| n == category || n == skill.name);
        pool += self.user.sum(K::OwnWeaponDice, |n| n == name);

        let covers = |s: &str| {
            let fields = ["spec", "spec2", "category"].map(|f| self.item.field(f));
            let mut names = fields.into_iter().chain([name.as_str()]);
            names.any(|n| n.eq_ignore_ascii_case(s))
        };
        let special = known.specializations.iter();
        let special = special.filter(|s| skill.exotic.is_none() && covers(&s.name));
        match special.max_by_key(|s| s.bonus) {
            Some(s) => (Some((pool + i32::from(s.bonus)).max(0)), s.name.clone()),
            None => (Some(pool.max(0)), String::new()),
        }
    }
}
