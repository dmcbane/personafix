# House rules: every option of both Chummers

What ChummerGenSR4 (4) and Chummer 5a (5) let a table decide, by the name each option has in their
settings files, and what stands for it here. Ours are in `crates/core/src/model/rule_table.rs`;
`crates/data/src/preset_rules.rs` reads the ones that Chummer 5a's own ways of making a character
change. An ignored test (`crates/data/tests/house_rules_doc.rs`) checks that no option is missing.

- **applied**: a number changes with it (`changing_any_rule_changes_something` in
  `crates/core/tests/house_rules.rs` checks each of ours).
- **not relevant**: it is about something this program does another way.
- **not done**: it would change a rule, and we don't have it.

SR6 has none of these options. Its own are methods of making a character (`sr6_methods`), the choice
of books, and the optional rules of the Companion (below).

Rules are saved with the character (`build.house`, over `build.rules`, which the way of making it
brought). Changing them later is an event; what was paid stays paid.

## How a character is made

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `name`, `id`, `gameplayoptionname`, `defaultbuild`, `settings` | 4 5 | What the settings are called | Name of a set | applied |
| `buildmethod`, `buildpoints`, `sumtoten`, `priorityarray`, `prioritytable` | 4 5 | Method and budget | Build method | applied |
| `availability` | 4 5 | Highest availability at creation | Highest availability | applied |
| `qualitykarmalimit` | 5 | Limit on qualities | Most points of positive, and of negative, qualities | applied |
| `nuyenmaxbp`, `unrestrictednuyen` | 4 5 | How much can be turned into nuyen | Most points or karma turned into nuyen (set it high for no limit) | applied |
| `chargenkarmatonuyenexpression` | 5 | Nuyen for karma at creation | Nuyen for a point of karma | applied when it is a multiple of karma; anything else is an error |
| `nuyenperbp`, `karmanuyenper` | 4 | Nuyen for a point | Nuyen for a build point / for a point of karma | applied |
| `contactpointsexpression`, `freekarmacontacts`, `freekarmacontactsmultiplier`, `freecontactsmultiplierenabled` | 4 5 | Free contacts by Charisma | Free contact points for each Charisma | applied |
| `freecontactsflat`, `freecontactsflatnumber` | 4 | Free contacts besides | Free contact points besides | applied |
| `knowledgepointsexpression`, `freekarmaknowledgemultiplier`, `freekarmaknowledgemultiplierenabled` | 5 | Free knowledge | Free knowledge points for each Intuition and Logic | applied |
| `freekarmaknowledge` | 4 | Free knowledge in karma builds | Free knowledge points when building with karma | applied |
| `usetotalvalueforcontacts`, `usetotalvalueforknowledge` | 5 | Bonuses count for the free points | Bonuses to Charisma count for free contact points; Bonuses to Intuition and Logic count for free knowledge points | applied |
| `metatypecostskarma`, `metatypecostskarmamultiplier` | 4 5 | Karma for a metatype | Price of a metatype when building with karma | applied |
| `maxnumbermaxattributescreate`, `allow2ndmaxattribute` | 5 | Attributes at their maximum | Attributes that can start at their maximum | applied |
| `allowexceedattributebp` | 4 | More than half on attributes | At most half of the points go to attributes | applied |
| `maxskillratingcreate`, `maxknowledgeskillratingcreate` | 5 | Highest skills | Highest active skill, knowledge skill, skill group | applied |
| `maxmartialarts`, `maxmartialtechniques` | 5 | Martial arts at creation | Martial arts; Martial arts techniques | applied |
| `bannedwaregrades`, `grade` | 5 | Grades that can't be had at creation | Greyware, Betaware, Deltaware, Gammaware, Omegaware can be bought | applied |
| `exceedpositivequalities`, `exceednegativequalities` | 4 5 | Limits on qualities off | No limit on positive / negative qualities | applied |
| `exceedpositivequalitiescostdoubled` | 5 | Dearer beyond the limit | Positive qualities beyond the limit cost double | applied |
| `exceednegativequalitieslimit`, `exceednegativequalitiesnobonus` | 4 5 | Nothing for more drawbacks | Negative qualities beyond the limit give nothing | applied; in SR4 enemies count as well |
| `enableenemytracking`, `enemykarmaqualitylimit`, `karmaenemy` | 5 | Enemies in SR5 | Enemies give karma; Enemies count to the most negative qualities; price list: Enemy, for each point | applied |
| `karmacarryover`, `nuyencarryover` | 4 5 | Kept for play | Most karma / nuyen kept for play | applied |
| `breakskillgroupsincreatemode` | 4 5 | Skill groups broken at creation | Skills can be raised above their group | applied. Chummer 5 means the opposite of the name |
| `usepointsonbrokengroups` | 5 | Skill points for broken groups | Skill points can raise them there | applied |
| `compensateskillgroupkarmadifference` | 5 | Skills raised together at the price of their group | Skills of a group that are raised together cost what the group would | applied |
| `specializationsbreakskillgroups` | 5 | A specialization breaks a group | A specialization breaks a skill group | applied |
| `allowpointbuyspecializationsonkarmaskills` | 5 | Skill points for specializations of skills bought with karma | Skill points buy specializations of skills learned with karma | applied |
| `reverseattributepriorityorder` | 5 | Which levels of an attribute the points pay for | Points pay the last levels of an attribute, and karma the ones below | applied |
| `priorityspellsasadeptpowers` | 5 | Mystic adepts: power points in place of the priority's spells | - | not relevant: Chummer 5 saves the option but nothing reads it |
| `mysaddppcareer` | 5 | Mystic adepts can buy power points in play | Mystic adepts can buy power points in play | applied |
| `mysadeptsecondmagattribute` | 5 | Mystic adepts have a second Magic for their powers | Mystic adepts have a second Magic for their powers | applied |
| `allowinitiationincreatemode` | 5 | Initiation at creation | New characters can initiate or submerge | applied |
| `unclampattributeminimum` | 5 | Attributes below nothing | Attributes can start below nothing | applied |
| `allowtechnomancerschooling` | 5 | Schooling makes submersion cheaper | Schooling makes submersion cheaper too | applied |
| `autobackstory`, `translate`, `altcode`, `order`, `enabled` | 5 | Writes a background story; and parts of other settings | - | not relevant |

## Karma prices

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `karmacost`, `karmaattribute`, `alternatemetatypeattributekarma` | 4 5 | Attributes | Attribute, times the new rating; Price attributes as if every metatype started at 1 | applied |
| `karmanewactiveskill`, `karmaimproveactiveskill`, `karmanewskillgroup`, `karmaimproveskillgroup` | 4 5 | Skills and groups | New active skill; Active skill; New skill group; Skill group | applied |
| `karmanewknowledgeskill`, `karmaimproveknowledgeskill`, `karmaspecialization`, `karmaknospecialization` | 4 5 | Knowledge and specializations | New knowledge skill; Knowledge skill; Specialization; Specialization of a knowledge skill | applied |
| `karmaspell`, `karmanewcomplexform`, `karmaimprovecomplexform`, `karmacomplexformskillsoft` | 4 5 | Spells and forms | Spell, ritual or preparation; New complex form; Complex form; Skillsoft form | applied |
| `karmacomplexformoption` | 4 | Options of complex forms | Option of a complex form, for each rating | applied |
| `alternatecomplexformcost` | 4 | Complex forms cost the same whatever their rating (Unwired p. 39) | Complex forms cost what a spell does, whatever their rating | applied |
| `karmainitiation`, `karmainitiationflat`, `karmametamagic`, `karmaenhancement`, `karmamysadpp` | 4 5 | Initiation | Grade of initiation or submersion; And more for each grade; Metamagic or echo beyond one a grade; Adept enhancement; Power point of a mystic adept | applied |
| `karmaspirit`, `karmaspiritfettering` | 4 5 | Spirits and sprites | Service of a spirit or task of a sprite; Keeping a spirit | applied |
| `karmaquality`, `dontdoublequalities` | 4 5 | Qualities | Quality, for each point; Qualities cost double in play | applied |
| `dontdoublequalityrefunds` | 5 | Buying off drawbacks | Buying off a drawback costs double | applied |
| `karmacontact` | 4 5 | Contacts, in creation and in play | Contact, for each point | applied |
| `karmamaneuver`, `karmatechnique`, `freemartialartspecialization` | 4 5 | Martial arts | Martial art; Martial arts technique; Martial arts maneuver; Martial arts give the specializations they allow for nothing | applied |
| `karmanewaiprogram`, `karmanewaiadvancedprogram` | 5 | Programs of an A.I. | Program of an A.I.; Advanced program of an A.I. | applied |
| `karmajoingroup`, `karmaleavegroup` | 4 | Joining and leaving a magical group | Joining / leaving a magical group | applied |
| `karmajoingroup`, `karmaleavegroup` | 5 | Joining and leaving a magical group | - | not relevant: Chummer 5 saves the option but nothing reads it, and joining is free there as here |
| `specialkarmacostbasedonshownvalue` | 4 | Magic priced by what Essence leaves of it | Raise Magic and Resonance from what lost Essence left of them | applied |
| `specialkarmacostbasedonshownvalue` | 5 | Whether a cyberadept wins back Resonance | Cyberadepts win back Resonance lost to cyberware | applied; off when Chummer's option is on |
| `specialattributekarmalimit` | 4 | Edge, Magic and Resonance stay out of the half for attributes | With karma, Edge, Magic and Resonance count for that half | applied |
| `nuyenperbpwftm`, `nuyenperbpwftp` | 5 | Working for the Man, and for the People | Nuyen for a point of karma when working for the Man / for the people | applied. Chummer 5 uses the second number for both; here each has its own |
| `karmapowerfocus`, `karmaweaponfocus`, `karmacenteringfocus`, `karmamaskingfocus`, `karmaspellcastingfocus`, `karmaritualspellcastingfocus`, `karmacounterspellingfocus`, `karmasustainingfocus`, `karmasummoningfocus`, `karmabanishingfocus`, `karmabindingfocus`, `karmaanchoringfocus`, `karmashieldingfocus`, `karmadiviningfocus`, `karmadowsingfocus`, `karmainfusionfocus`, `karmasymboliclinkfocus`, `karmaalchemicalfocus`, `karmadisenchantingfocus`, `karmaflexiblesignaturefocus`, `karmaspellshapingfocus`, `karmaqifocus` | 4 5 | Bonding each kind of focus | The group Bonding a focus | applied |

## Build point prices

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `bpcost`, `bpattribute`, `bpattributemax`, `bpactiveskill`, `bpactiveskillspecialization`, `bpskillgroup`, `bpknowledgeskill`, `bpspell`, `bpfocus`, `bpspirit`, `bpcomplexform`, `bpcontact`, `bpmartialart`, `bpmartialartmaneuver` | 4 | What things cost in build points | The group Build point prices | applied |
| `bpcomplexformoption` | 4 | Options of complex forms | Option of a complex form, for each rating | applied |

## Skills and magic

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `maxskillrating`, `maxknowledgeskillrating` | 5 | Highest skills in play | Highest skill | applied, one number for both kinds |
| `allowskillregrouping` | 4 5 | Skills can become a group again | Skills that are equal again count as a group again | applied |
| `capskillrating` | 4 | Limit on dice | Skill dice stop at 20, or twice attribute and skill if that is more | applied |
| `enforceskillmaximummodifiedrating` | 4 | Limit on bonuses to a skill | Bonuses raise a skill by at most half of it | applied |
| `skilldefaultingincludesmodifiers` | 4 | Bonuses to untrained tests | Bonuses count for untrained tests | applied |
| `spiritforcebasedontotalmag` | 4 | Force of a mystic adept's spirits | Mystic adepts can call spirits by all of their Magic, not only what isn't in powers | applied. That Magic limits the Force of spirits is new here |
| `spiritforcebasedontotalmag` | 5 | Force of spirits by Magic with bonuses | Bonuses to Magic count for the Force of spirits | applied |
| `freespiritpowerpointsmag` | 4 5 | Power points of free spirits | Free spirits have a power point for each Magic, not Edge | applied in 4; 5 has no free spirits to choose |
| `boundspiritexpression`, `registeredspriteexpression`, `compiledspriteexpression` | 5 | How many spirits and sprites can serve | Bound spirits / Registered sprites for each Charisma; Logic, not Charisma, counts for sprites | applied when it is Charisma, or Logic for sprites, times a number; anything else is an error |
| `allowhigherstackedfoci` | 4 5 | Stacked foci beyond the limit | Stacked foci can have more than Force 6 together | applied. Stacks are new here |
| `extendanydetectionspell` | 4 | Any detection spell can be extended | Any detection spell can be extended | applied |
| `extendanydetectionspell` | 5 | Any detection spell can be extended | - | not relevant: Chummer saves the option but nothing reads it |
| `allowlimitedspellsforbarehandedadept` | 4 5 | Limited spells for some adepts | - | not relevant: Chummer saves the option but nothing reads it |
| `ignoreart` | 5 | Arts before metamagics | Arts aren't needed for what builds on them | applied |
| `ignorecomplexformlimit` | 5 | Number of complex forms | - | not relevant: Chummer saves the option but nothing reads it |
| `increasedimprovedabilitymodifier` | 5 | How far an adept improves a skill | Improved Ability goes to one and a half times the skill, not half | applied |
| `alternatematrixattribute`, `technomancerallowautosoft` | 4 | Logic for programs; autosofts for technomancers | Complex forms are rolled with an attribute, not their rating; Technomancers can learn autosofts | applied |
| `dicepenaltysustaining` | 5 | Dice lost for each spell sustained | Dice lost for each spell or complex form that is kept up | applied. What is kept up is new here, for SR4 as well |

## Money

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `multiplyrestrictedcost`, `restrictedcostmultiplier`, `multiplyforbiddencost`, `forbiddencostmultiplier` | 4 5 | Dearer illegal goods | Price of restricted / forbidden items, in percent, by the item with all its parts | applied |
| `licenserestricted` | 5 | Licences are chosen among the restricted things you have | Licences are for one thing the character has | applied |
| `allowcustomtransgenics` | 4 | Custom transgenics | Bioware can be bought as transgenics | applied |
| `allowobsolescentupgrade` | 4 | Obsolescent vehicles can be modernised | Obsolescent vehicles can be modernized, not only obsolete ones | applied. Modernizing is new here |
| `allowfreegrids` | 5 | Grids come with every lifestyle | Lifestyles come with grids even without the book that has them | applied |

## Body and augmentations

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `esslossreducesmaximumonly` | 4 5 | Essence loss and Magic | Lost Essence lowers only the most Magic or Resonance can be | applied |
| `essencedecimals`, `essenceformat`, `donotroundessenceinternally` | 4 5 | How the Essence of each augmentation is rounded | Decimals that the Essence of each augmentation is rounded to. The sum is kept in hundredths | applied |
| `essencemodifierpostexpression` | 5 | A formula of one's own over what grades and qualities make of an Essence cost | - | not done: rules here are numbers, not formulas. Nothing that comes with Chummer uses it; a settings file that does is reported on import |
| `allowcyberwareessdiscounts` | 4 | An Essence discount typed in for one item | Augmentations can be bought with less Essence | applied |
| `allowcyberwareessdiscounts` | 5 | An Essence discount typed in for one item | - | not relevant: Chummer saves the option but nothing reads it |
| `allowbiowaresuites` | 4 5 | Suites of bioware | Suites of bioware can be bought | applied. The suites come from custom data, as in Chummer |
| `limbcount`, `excludelimbslot`, `limb` | 4 5 | What counts as a limb | Limbs that attributes are averaged over; A cyberskull / cybertorso counts as a limb | applied |
| `redlinerexclusion` | 5 | Limbs for Redliner and the like | A cyberskull / cybertorso counts for qualities that reward many cyberlimbs | applied |
| `dontusecyberlimbcalculation` | 5 | Limbs don't count | Cyberlimbs don't change the character's attributes | applied |
| `cyberlimbattributebonuscap`, `cyberlimbattributebonuscapoverride` | 5 | Limit on enhanced limbs | Most a limb's attribute can be enhanced by | applied |
| `cyberlegmovement` | 5 | Walking on cyberlegs | Two cyberlegs decide how fast the character walks | applied |

## Combat and gear

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `ignorearmorencumbrance`, `noarmorencumbrance` | 4 5 | Armor never slows | Heavy armor slows the wearer down | applied |
| `nosinglearmorencumbrance` | 4 | One piece never slows | Even when it is a single piece | applied in SR4; Chummer 5 has the setting but doesn't use it |
| `alternatearmorencumbrance` | 4 | Strength carries armor | Strength helps to carry armor | applied |
| `carrylimitexpression`, `liftlimitexpression` | 5 | Weight that can be carried and lifted | Kilograms that can be carried / lifted for each Strength | applied when it is Strength times a number; anything else is an error. Weights are new here; few things in the data have one |
| `encumbranceintervalexpression` | 5 | How far a load goes until it costs more | Kilograms beyond that for each step of what follows | applied when it is a number |
| `doencumbrancepenaltyphysicallimit`, `encumbrancepenaltyphysicallimit`, `doencumbrancepenaltymovementspeed`, `encumbrancepenaltymovementspeed`, `doencumbrancepenaltyagility`, `encumbrancepenaltyagility`, `doencumbrancepenaltyreaction`, `encumbrancepenaltyreaction`, `doencumbrancepenaltywoundmodifier`, `encumbrancepenaltywoundmodifier` | 5 | What a load costs | Taken from the Physical limit / speed / Agility / Reaction / Dice taken from every test | applied |
| `weightformat` | 5 | How weights are written | - | not relevant: it is only how a number looks |
| `mininitiativedice`, `maxinitiativedice`, `mincoldsiminitiativedice`, `maxcoldsiminitiativedice`, `minhotsiminitiativedice`, `maxhotsiminitiativedice` | 5 | Initiative dice | Fewest and most initiative dice, and those in cold and hot sim | applied |
| `minastralinitiativedice`, `maxastralinitiativedice` | 5 | Initiative dice in astral space | Dice of astral initiative, and the most of them | applied |
| `strengthaffectsrecoil` | 4 | The strong shoot steadier | Strength of 6 or more helps against recoil | applied |
| `restrictrecoil` | 4 5 | One recoil part of a kind counts | Of the recoil parts of one kind only the best counts | applied |
| `enforcecapacity` | 4 5 | Capacity and slots | Parts have to fit in what they are put in | applied |
| `maximumarmormodifications`, `armorsuitcapacity` | 4 | Ways to limit what goes into armor | Armor without, and with, a capacity takes only so much | applied. Chummer 5 has both but reads neither |
| `uncappedarmoraccessorybonuses` | 5 | Armor accessories beyond Strength | Armor worn over other armor counts beyond Strength | applied |
| `armordegredation` | 4 5 | Damaged armor | Armor can be damaged, in play under Belongings | applied |
| `morelethalgameplay` | 4 5 | Deadlier weapons | More damage from every weapon (theirs is 2) | applied |
| `unarmedimprovementsapplytoweapons` | 5 | Unarmed bonuses for weapons | Bonuses to unarmed damage count for weapons of that skill | applied |
| `alloweditpartofbaseweapon` | 4 5 | Built-in parts of a weapon can be removed | Parts can always be removed | not relevant |
| `dronemods`, `dronearmorflatnumber`, `dronearmormultiplierenabled` | 5 | Armor of drones: no limit with the rules for modified drones, else Body and Armor, or a multiple of that | Most armor of a drone, as a share of its Body and Armor | applied |
| `dronemodsmaximumpilot` | 5 | Limit on the Pilot of drones | A drone's Pilot stops at twice what it was sold with | applied |
| `automaticcopyprotection`, `automaticregistration` | 4 | Programs come with these for nothing | Programs are bought with copy protection / registered | applied, when their book is in use |
| `calculatecommlinkresponse`, `ergonomicprogramlimit` | 4 | Programs slow a commlink down, ergonomic ones don't | Running programs lower Response / Ergonomic programs don't count for that | applied |
| `usecalculatedvehiclesensorratings` | 4 | Sensor rating of vehicles | A vehicle's Sensor is the average of the functions in it | applied |
| `usecalculatedpublicawareness` | 5 | Public awareness follows from the rest | Street cred and notoriety add to public awareness | applied. SR4 has this in the rulebook, and here it can be turned off |

## Books and data

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `books`, `book` | 4 5 | Books in use | Books | applied |
| `customdatadirectorynames`, `directoryname` | 5 | Folders with the table's own data | See `custom-data.md` | applied; ways of making a character bring theirs, and the app says which folders aren't on the computer |

## The program itself

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `confirmdelete`, `confirmkarmaexpense`, `createbackuponcareer`, `allowskilldicerolling`, `printexpenses`, `printleadershipalternates`, `printarcanaalternates`, `printnotes`, `printzeroratingskills`, `nuyenformat` | 4 5 | Questions, backups, dice, printing and formats | - | not relevant |

## Optional rules of SR6

From the Sixth World Companion. All are off at first; `every_optional_rule_changes_something` in
`crates/core/src/rules/sr6_creation.rs` checks each.

| Rule | Page | Ours | State |
|---|---|---|---|
| Alternate mystic adept | 148 | `alternate_mystics` | applied, with priorities only: the page speaks of splitting the Magic of the priority. Half a power point goes with each point of Magic lost |
| Unrestricted skill ranks | 153 | `skill_in_play`, 99 for no limit | applied |
| Expanded specializations | 153 | `free_specializations` | applied |
| Working for the Man or the people | 153 | `work_for_karma`, `karma_to_nuyen`, `nuyen_to_karma` | applied; the other rate, for augmentations only, isn't |
| Alternate SIN qualities | 155 | `sin_kinds` | applied; what they do to reputation and Heat is a reminder |
| Transhumanism | 146 | `transhumanism` | applied. Only without Magic and Resonance |
| Latent awakening | 146 | `late_awakening` | applied. Not for transhumanists, whom the sidebar sets against it. Essence lost before only lowers the maximum. A mystic adept gets no power points this way, as those are chosen at the start |
| Burning out | 146 | `burning_out` | applied when Essence takes the last point; who only starts at 0 is safe |
| Strength in Close Combat | 150 | `strength_for_agility` | applied as a second roll beside the usual one, with bare hands and weapons that have Strength in their Attack Rating. That both hands are used is up to the player |
| High Strength and damage, and recoil | 150 | `strong_damage`, `strong_recoil` | applied. Not on top of what a weapon has of this by itself, and no less recoil in the off hand |
| Six Minor Actions | 151 | `six_minor_actions` | applied |
| Gland that stacks | 149 | `stacking_gland` | applied. One bought before 0.127.0 has to be bought anew |
| Twitchy wires | 153 | `twitchy_reflexes` | applied: always to Con and Influence, by choice to Engineering, Stealth and Biotech. An augmentation that isn't in use disturbs nothing |
| Armor lessens Physical damage | 149 | `armor_stuns` | the sheet shows how many boxes |
| Lifestyle and healing | 145 | `lifestyle_healing` | applied; the best home in use counts. Hospitals and DocWagon are left to the player, as is the longer test of life on the street |
| First aid for the augmented | 145 | `healing_ports` | applied, as a choice for each treatment |
| Bioware heals naturally | 145 | `bioware_heals` | applied |
| Faster Edge resets | 143 | `edge_by_scene` | applied: the button for a new session is one for a new scene |
| Higher Edge gains | 143 | `edge_per_test` | applied: 3 for each test instead of 2 in a round. The player says when the next test begins |
| Edge banking | 143 | `edge_bank` | applied: what is too much goes into the bank, which is empty after the round. What others put in or take is set by hand |
| Edge as dice | 144 | `edge_as_dice` | applied to the next roll. Dice taken from the other side are left to the table |
| Rebalanced Edge qualities | 144 | `cheap_edge` | a reminder with each quality |
| New Edge actions, Philosophical Debate Club | 144, 157 | `edge_actions` | listed; prices that depend on the target are paid point by point |
| Stacking advantage, streamlined Edge | 144 | - | decided at the table: the app doesn't compare Attack and Defense Rating |
| Bleeding | 145 | `bleeding` | applied: it begins when more Physical boxes than Body are filled at once, and ends with any box healed. The test that stops it is left to who rolls it |
| Increased overflow lethality | 145 | `deaths_door` | applied: the rounds are counted, and the app says which is the last. Nobody dies by themselves |
| Drug addiction | 154 | `addiction_tests` | applied, for drugs and for anything written in by hand. Weeks come from the calendar: this one and the last count as two weeks. What the lifestyle costs more is only said, and the days without are counted by hand |
| Enhanced aspected magicians | 148 | `better_aspected` | applied: a dram for a hit against drain of spells and spirits, or as many preparations at once as Magic, each with its own drain |
| Faster preparations | 148 | - | decided at the table: the app doesn't time them |
| Free will, spirit doorways, blasts, dodging as a threshold, two weapons at once, overwatch, better ammunition and rockets, noise, speed intervals, practice, SIN checks, availability | 147-155 | - | decided at the table: no number on the sheet changes |
