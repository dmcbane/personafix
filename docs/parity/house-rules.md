# House rules: every option of both Chummers

What ChummerGenSR4 (4) and Chummer 5a (5) let a table decide, by the name each option has in their
settings files, and what stands for it here. Ours are in `crates/core/src/model/rule_table.rs`;
`crates/data/src/preset_rules.rs` reads the ones that Chummer 5a's own ways of making a character
change. An ignored test (`crates/data/tests/house_rules_doc.rs`) checks that no option is missing.

- **applied**: a number changes with it (`changing_any_rule_changes_something` in
  `crates/core/tests/house_rules.rs` checks each of ours).
- **not relevant**: it is about something this program does another way.
- **not done**: it would change a rule, and we don't have it.

SR6 has none of these. Its own options are methods of making a character (`sr6_methods`) and the
choice of books.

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
| `usetotalvalueforcontacts`, `usetotalvalueforknowledge` | 5 | Bonuses count for the free points | - | not done: the natural value counts |
| `metatypecostskarma`, `metatypecostskarmamultiplier` | 4 5 | Karma for a metatype | Price of a metatype when building with karma | applied |
| `maxnumbermaxattributescreate`, `allow2ndmaxattribute` | 5 | Attributes at their maximum | Attributes that can start at their maximum | applied |
| `allowexceedattributebp` | 4 | More than half on attributes | At most half of the points go to attributes | applied |
| `maxskillratingcreate`, `maxknowledgeskillratingcreate` | 5 | Highest skills | Highest active skill, knowledge skill, skill group | applied |
| `maxmartialarts`, `maxmartialtechniques` | 5 | Martial arts at creation | Martial arts; Martial arts techniques | applied |
| `bannedwaregrades`, `grade` | 5 | Grades that can't be had at creation | Betaware, Deltaware, Gammaware can be bought | applied; other grades aren't barred by it |
| `exceedpositivequalities`, `exceednegativequalities` | 4 5 | Limits on qualities off | No limit on positive / negative qualities | applied |
| `exceedpositivequalitiescostdoubled` | 5 | Dearer beyond the limit | Positive qualities beyond the limit cost double | applied |
| `exceednegativequalitieslimit`, `exceednegativequalitiesnobonus` | 4 5 | Nothing for more drawbacks | Negative qualities beyond the limit give nothing | applied; in SR4 enemies count as well |
| `enableenemytracking`, `enemykarmaqualitylimit`, `karmaenemy` | 5 | Enemies in SR5 | - | not done: SR5 characters have no enemies here |
| `karmacarryover`, `nuyencarryover` | 4 5 | Kept for play | Most karma / nuyen kept for play | applied |
| `breakskillgroupsincreatemode`, `usepointsonbrokengroups`, `compensateskillgroupkarmadifference` | 4 5 | Skill groups broken at creation | - | not done: groups and their skills are separate choices here |
| `specializationsbreakskillgroups` | 5 | A specialization breaks a group | - | not done |
| `allowpointbuyspecializationsonkarmaskills` | 5 | Skill points for specializations of skills bought with karma | - | not done |
| `reverseattributepriorityorder` | 5 | Which levels of an attribute the points pay for | - | not done |
| `priorityspellsasadeptpowers`, `mysadeptsecondmagattribute`, `mysaddppcareer` | 5 | Mystic adepts: power points from spells, a second Magic, power points in play | - | not done |
| `allowinitiationincreatemode` | 5 | Initiation at creation | Always possible, and priced | not relevant |
| `unclampattributeminimum` | 5 | Attributes below nothing | - | not done |
| `allowtechnomancerschooling` | 5 | Schooling makes submersion cheaper | Offered; the player decides | not relevant |
| `autobackstory`, `translate`, `altcode`, `order`, `enabled` | 5 | Writes a background story; and parts of other settings | - | not relevant |

## Karma prices

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `karmacost`, `karmaattribute`, `alternatemetatypeattributekarma` | 4 5 | Attributes | Attribute, times the new rating; Price attributes as if every metatype started at 1 | applied |
| `karmanewactiveskill`, `karmaimproveactiveskill`, `karmanewskillgroup`, `karmaimproveskillgroup` | 4 5 | Skills and groups | New active skill; Active skill; New skill group; Skill group | applied |
| `karmanewknowledgeskill`, `karmaimproveknowledgeskill`, `karmaspecialization`, `karmaknospecialization` | 4 5 | Knowledge and specializations | New knowledge skill; Knowledge skill; Specialization; Specialization of a knowledge skill | applied |
| `karmaspell`, `karmanewcomplexform`, `karmaimprovecomplexform`, `karmacomplexformskillsoft` | 4 5 | Spells and forms | Spell, ritual or preparation; New complex form; Complex form; Skillsoft form | applied |
| `karmacomplexformoption`, `alternatecomplexformcost` | 4 | Options of complex forms | - | not done: options have no price of their own here |
| `karmainitiation`, `karmainitiationflat`, `karmametamagic`, `karmaenhancement`, `karmamysadpp` | 4 5 | Initiation | Grade of initiation or submersion; And more for each grade; Metamagic or echo beyond one a grade; Adept enhancement; Power point of a mystic adept | applied |
| `karmaspirit`, `karmaspiritfettering` | 4 5 | Spirits and sprites | Service of a spirit or task of a sprite; Keeping a spirit | applied |
| `karmaquality`, `dontdoublequalities` | 4 5 | Qualities | Quality, for each point; Qualities cost double in play | applied |
| `dontdoublequalityrefunds` | 5 | Buying off drawbacks | The price can be changed when a quality is removed | not relevant |
| `karmacontact` | 4 5 | Contacts, in creation and in play | Contact, for each point | applied |
| `karmamaneuver`, `karmatechnique`, `freemartialartspecialization` | 4 5 | Martial arts | Martial art; Martial arts technique; Martial arts maneuver | applied, but not the free specialization |
| `karmanewaiprogram`, `karmanewaiadvancedprogram` | 5 | Programs of an A.I. | Program of an A.I.; Advanced program of an A.I. | applied |
| `karmajoingroup`, `karmaleavegroup` | 4 5 | Joining and leaving a magical group | - | not done: groups aren't tracked; karma can be spent by hand |
| `specialkarmacostbasedonshownvalue`, `specialattributekarmalimit` | 4 5 | Magic priced by what Essence leaves of it | - | not done |
| `nuyenperbpwftm`, `nuyenperbpwftp` | 5 | Working for the Man, and for the People | - | not done: both are entered by hand as karma and nuyen |
| `karmapowerfocus`, `karmaweaponfocus`, `karmacenteringfocus`, `karmamaskingfocus`, `karmaspellcastingfocus`, `karmaritualspellcastingfocus`, `karmacounterspellingfocus`, `karmasustainingfocus`, `karmasummoningfocus`, `karmabanishingfocus`, `karmabindingfocus`, `karmaanchoringfocus`, `karmashieldingfocus`, `karmadiviningfocus`, `karmadowsingfocus`, `karmainfusionfocus`, `karmasymboliclinkfocus`, `karmaalchemicalfocus`, `karmadisenchantingfocus`, `karmaflexiblesignaturefocus`, `karmaspellshapingfocus`, `karmaqifocus` | 4 5 | Bonding each kind of focus | The group Bonding a focus | applied |

## Build point prices

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `bpcost`, `bpattribute`, `bpattributemax`, `bpactiveskill`, `bpactiveskillspecialization`, `bpskillgroup`, `bpknowledgeskill`, `bpspell`, `bpfocus`, `bpspirit`, `bpcomplexform`, `bpcontact`, `bpmartialart`, `bpmartialartmaneuver` | 4 | What things cost in build points | The group Build point prices | applied |
| `bpcomplexformoption` | 4 | Options of complex forms | - | not done: as with karma |

## Skills and magic

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `maxskillrating`, `maxknowledgeskillrating` | 5 | Highest skills in play | Highest skill | applied, one number for both kinds |
| `allowskillregrouping` | 4 5 | Skills can become a group again | As the rulebooks: never in SR4, always in SR5 | not done |
| `capskillrating`, `enforceskillmaximummodifiedrating`, `skilldefaultingincludesmodifiers` | 4 | Limits on bonuses to skills, and bonuses to untrained tests | - | not done |
| `spiritforcebasedontotalmag` | 4 5 | Spirits by Magic with bonuses | - | not relevant: the Force of a spirit is typed in |
| `freespiritpowerpointsmag` | 4 5 | Power points of free spirits | Free spirits have a power point for each Magic, not Edge | applied in 4; 5 has no free spirits to choose |
| `boundspiritexpression`, `registeredspriteexpression`, `compiledspriteexpression` | 5 | How many spirits and sprites can serve | - | not done: their number isn't limited |
| `allowhigherstackedfoci` | 4 5 | Stacked foci beyond the limit | - | not done: the limit isn't checked |
| `extendanydetectionspell`, `allowlimitedspellsforbarehandedadept` | 4 5 | Which spells can be extended or limited | - | not done |
| `ignoreart`, `ignorecomplexformlimit`, `increasedimprovedabilitymodifier` | 5 | Arts before metamagics; number of complex forms; an adept power's limit | - | not done |
| `alternatematrixattribute`, `technomancerallowautosoft` | 4 | Logic for programs; autosofts for technomancers | - | not done |
| `dicepenaltysustaining` | 5 | Dice lost for each spell sustained | - | not done: sustained spells aren't tracked in SR5 |

## Money

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `multiplyrestrictedcost`, `restrictedcostmultiplier`, `multiplyforbiddencost`, `forbiddencostmultiplier` | 4 5 | Dearer illegal goods | Price of restricted / forbidden items, in percent, by the item with all its parts | applied |
| `licenserestricted` | 5 | Reminds of licences | - | not done |
| `allowcustomtransgenics` | 4 | Custom transgenics | - | not done |
| `allowobsolescentupgrade` | 4 | Obsolescent vehicles can be modernised | - | not done |
| `allowfreegrids` | 5 | Grids come with every lifestyle | - | not done |

## Body and augmentations

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `esslossreducesmaximumonly` | 4 5 | Essence loss and Magic | Lost Essence lowers only the most Magic or Resonance can be | applied |
| `essencedecimals`, `essenceformat`, `donotroundessenceinternally`, `essencemodifierpostexpression` | 4 5 | How Essence is rounded and shown | Essence is kept in hundredths | not relevant |
| `allowcyberwareessdiscounts` | 4 5 | An Essence discount typed in for one item | - | not done |
| `allowbiowaresuites` | 4 5 | Suites of bioware | - | not done |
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
| `doencumbrancepenaltyagility`, `doencumbrancepenaltymovementspeed`, `doencumbrancepenaltyphysicallimit`, `doencumbrancepenaltyreaction`, `doencumbrancepenaltywoundmodifier`, `encumbranceintervalexpression`, `encumbrancepenaltyagility`, `encumbrancepenaltymovementspeed`, `encumbrancepenaltyphysicallimit`, `encumbrancepenaltyreaction`, `encumbrancepenaltywoundmodifier`, `carrylimitexpression`, `liftlimitexpression`, `weightformat` | 5 | Weight of everything carried | - | not done: items have no weight here |
| `mininitiativedice`, `maxinitiativedice`, `mincoldsiminitiativedice`, `maxcoldsiminitiativedice`, `minhotsiminitiativedice`, `maxhotsiminitiativedice` | 5 | Initiative dice | Fewest and most initiative dice, and those in cold and hot sim | applied |
| `minastralinitiativedice`, `maxastralinitiativedice` | 5 | Initiative dice in astral space | - | not done: astral initiative isn't shown in SR5 |
| `strengthaffectsrecoil` | 4 | The strong shoot steadier | Strength of 6 or more helps against recoil | applied |
| `restrictrecoil` | 4 5 | One recoil part of a kind counts | Always as the rulebook | not done |
| `enforcecapacity` | 4 5 | Capacity and slots | Parts have to fit in what they are put in | applied |
| `maximumarmormodifications`, `armorsuitcapacity` | 4 5 | Ways to limit what goes into armor | - | not done; Chummer 5 has the first but doesn't use it |
| `uncappedarmoraccessorybonuses`, `armordegredation`, `morelethalgameplay`, `unarmedimprovementsapplytoweapons` | 4 5 | Armor accessories beyond Strength; damaged armor; deadlier weapons; unarmed bonuses for weapons | Damaged armor counts in SR4 without a setting | not done |
| `alloweditpartofbaseweapon` | 4 5 | Built-in parts of a weapon can be removed | Parts can always be removed | not relevant |
| `dronemods`, `dronemodsmaximumpilot`, `dronearmorflatnumber`, `dronearmormultiplierenabled` | 5 | Rules for modifying drones | - | not done |
| `automaticcopyprotection`, `automaticregistration`, `ergonomicprogramlimit`, `calculatecommlinkresponse`, `usecalculatedvehiclesensorratings` | 4 | Details of programs, commlinks and sensors | - | not done |
| `usecalculatedpublicawareness` | 5 | Public awareness follows from the rest | - | not done: it is worked out as the rulebook has it |

## Books and data

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `books`, `book` | 4 5 | Books in use | Books | applied |
| `customdatadirectorynames`, `directoryname` | 5 | Folders with the table's own data | See `custom-data.md` | applied, for the folders the player adds; a way of making a character that names some says so |

## The program itself

| Option | In | What it decides | Ours | State |
|---|---|---|---|---|
| `confirmdelete`, `confirmkarmaexpense`, `createbackuponcareer`, `allowskilldicerolling`, `printexpenses`, `printleadershipalternates`, `printarcanaalternates`, `printnotes`, `printzeroratingskills`, `nuyenformat` | 4 5 | Questions, backups, dice, printing and formats | - | not relevant |
