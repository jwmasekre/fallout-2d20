//! Shapes to start from: how the quest books put a campaign and a quest
//! together, with nothing of theirs in it.

use super::model::{Campaign, Foe, Kind, Link, LinkKind, Node, Outline};
use super::pacing::{side_quests_for, Gap};
use super::slots::{Example, ABYSS, FLUSH, STARTER, TALES, VISIT, WINTER};
use crate::encounter_tables::xp_budget;

/// Part of a shape.
#[derive(Debug, Clone, Default)]
struct Beat {
    /// For links; empty when nothing refers to it.
    key: &'static str,
    kind: Kind,
    title: &'static str,
    guide: &'static str,
    optional: bool,
    major: bool,
    milestone: bool,
    /// Levels above the start.
    level: Option<i64>,
    kids: Vec<Beat>,
}

type Ties = Vec<(&'static str, &'static str, LinkKind)>;

pub struct Shape {
    pub key: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub examples: &'static [Example],
    /// Levels a campaign of this shape usually covers.
    pub levels: i64,
}

const fn see(book: i64, page: i64, what: &'static str) -> Example {
    Example { book, page, what }
}

pub const CAMPAIGNS: &[Shape] = &[
    Shape {
        key: "prize",
        label: "the prize",
        about: "Three quests, one after the other, about one thing everybody wants. Short, easy to run, good for new players.",
        examples: &[see(STARTER, 5, "the three parts"), see(STARTER, 57, "ways it can end")],
        levels: 3,
    },
    Shape {
        key: "storm",
        label: "the gathering storm",
        about: "A wide-open region with something growing in it. Main quests come as the characters gain levels, then a war of several battles, then a journey there's no coming back from.",
        examples: &[see(WINTER, 14, "the flow of its quests"), see(WINTER, 8, "chapter by chapter")],
        levels: 16,
    },
    Shape {
        key: "road",
        label: "the road trip",
        about: "A town to get to know, then two roads to choose from, with stops on both, that meet again further on. Somebody is making things worse everywhere, and a clock is running.",
        examples: &[see(FLUSH, 5, "how its quests fit together"), see(FLUSH, 126, "picking a road")],
        levels: 15,
    },
    Shape {
        key: "tales",
        label: "tales",
        about: "Quests that stand on their own, a session or two each, with a thread between them if you like. Good when not everyone can make it every time.",
        examples: &[see(TALES, 1, "five of them"), see(ABYSS, 3, "a sixth"), see(VISIT, 1, "a seventh")],
        levels: 7,
    },
    Shape { key: "blank", label: "blank", about: "One chapter and one empty quest.", examples: &[], levels: 0 },
];

pub const QUESTS: &[Shape] = &[
    Shape {
        key: "job",
        label: "a job in three acts",
        about: "Hired, in over their heads, and a choice at the end.",
        examples: &[see(TALES, 24, "one"), see(ABYSS, 3, "another"), see(STARTER, 6, "another")],
        levels: 0,
    },
    Shape {
        key: "sides",
        label: "choosing sides",
        about: "Two groups, each with a point and a secret. Whoever the characters stand with, somebody loses.",
        examples: &[see(TALES, 46, "a town and a patrol"), see(FLUSH, 196, "two families")],
        levels: 0,
    },
    Shape {
        key: "site",
        label: "exploring a site",
        about: "One big place, with several things to find in any order before the way to the middle opens.",
        examples: &[see(VISIT, 12, "three keys"), see(WINTER, 215, "a facility, room by room")],
        levels: 0,
    },
    Shape {
        key: "hunted",
        label: "hunted",
        about: "Something is picking people off, and the characters have walked into its territory.",
        examples: &[see(TALES, 70, "one")],
        levels: 0,
    },
    Shape {
        key: "siege",
        label: "siege in stages",
        about: "Three battles, with time in between to get ready. What they do in between decides the last one.",
        examples: &[see(WINTER, 160, "staging the attacks"), see(WINTER, 166, "the quest")],
        levels: 0,
    },
    Shape {
        key: "contest",
        label: "a contest",
        about: "Everyone wants to win, nobody plays fair, and the prize has a catch.",
        examples: &[see(TALES, 84, "one")],
        levels: 0,
    },
    Shape {
        key: "stop",
        label: "a stop on the road",
        about: "A place they pass through, with trouble that isn't theirs unless they want it.",
        examples: &[see(FLUSH, 129, "a town on the way"), see(FLUSH, 155, "another")],
        levels: 0,
    },
    Shape {
        key: "side",
        label: "a small side quest",
        about: "Three scenes, one evening at most: somebody asks, something's wrong, it ends one way or another.",
        examples: &[see(WINTER, 109, "one"), see(FLUSH, 115, "one without a fight"), see(FLUSH, 118, "one with a mystery")],
        levels: 0,
    },
    Shape { key: "blank", label: "blank", about: "Nothing in it yet.", examples: &[], levels: 0 },
];

pub fn campaign_shape(key: &str) -> Option<&'static Shape> {
    CAMPAIGNS.iter().find(|s| s.key == key)
}

pub fn quest_shape(key: &str) -> Option<&'static Shape> {
    QUESTS.iter().find(|s| s.key == key)
}

// ---------------------------------------------------------------- quests

fn scene(title: &'static str, guide: &'static str) -> Beat {
    Beat { kind: Kind::Scene, title, guide, ..Default::default() }
}

fn act(title: &'static str, guide: &'static str, kids: Vec<Beat>) -> Beat {
    Beat { kind: Kind::Act, title, guide, kids, ..Default::default() }
}

impl Beat {
    fn key(self, key: &'static str) -> Beat {
        Beat { key, ..self }
    }

    fn maybe(self) -> Beat {
        Beat { optional: true, ..self }
    }

    fn at(self, level: i64) -> Beat {
        Beat { level: Some(level), ..self }
    }

    fn major(self) -> Beat {
        Beat { major: true, ..self }
    }
}

/// What's in a quest of this shape, and the choices inside it.
fn quest_beats(key: &str) -> (Vec<Beat>, Ties) {
    let mut ties = Vec::new();
    let beats = match key {
        "job" => vec![
            act("Act one: the job", "Who wants what, and a first sign that it isn't that simple.", vec![
                scene("The offer", "They meet whoever needs them. Give the players something to like and something to doubt."),
                scene("On the way", "A journey, an ambush or a warning. Let them learn one useful thing before they arrive."),
            ]),
            act("Act two: the place", "They get in, and find out what's really going on.", vec![
                scene("Getting in", "At least three ways: through the front, around the back, and with a good story."),
                scene("What's really going on", "The twist belongs here. They should have what they came for in sight, and a reason to hesitate."),
            ]),
            act("Act three: the choice", "They decide, and live with it.", vec![
                scene("The big decision", "Say what's at stake, then let them argue. Whatever they choose, somebody will object, perhaps with a gun."),
                scene("Getting paid", "Back to whoever sent them. Questions, thanks or blame, and a loose end."),
            ]),
        ],
        "sides" => vec![
            act("Act one: two stories", "Hear both, and believe each for a while.", vec![
                scene("The first side", "Make them likable, and leave a gap in their story."),
                scene("The other side", "The same events, seen from over here. No villains yet."),
                scene("What neither says", "A trace of each side's secret, for those who look.").maybe(),
            ]),
            act("Act two: it gets worse", "Something forces everyone's hand.", vec![
                scene("Trouble for both", "A danger that doesn't care about sides. Who do they help first?"),
                scene("Proof", "They find out what's true. What would each side do to keep it quiet?"),
            ]),
            act("Act three: showdown", "Stand with one, stop both, or make peace.", vec![
                scene("Choosing", "Let them say it to somebody's face. Making peace should be possible, and harder than fighting."),
                scene("Showdown", "The same battle, whoever they fight for: plan who is on the field for each choice."),
                scene("What's left", "Who holds the place now, and who had to go?"),
            ]),
        ],
        "site" => vec![
            act("Act one: the way in", "Why nobody has cleared this place out before.", vec![
                scene("The way there", "What the surroundings say about what's inside."),
                scene("The lay of the land", "Show them the locked middle early, and what it takes to open it."),
            ]),
            act("Act two: the keys", "In any order. Each part has its own mood and its own kind of problem.", vec![
                scene("First part: a fight", "Whoever has settled in here has what they need."),
                scene("Second part: a puzzle", "Machines, traps or an old safety routine. Time matters more than bullets."),
                scene("Third part: somebody to talk to", "They have the last piece, and a price."),
                scene("Off the path", "A room they don't need, with something worth the detour.").maybe(),
            ]),
            act("Act three: the middle", "What all of this was built around.", vec![
                scene("The heart of it", "The big fight, the big decision, or both at once."),
                scene("Getting out", "The place changes once they've been here. The way out isn't the way in."),
            ]),
        ],
        "hunted" => {
            ties.push(("lair", "stand", LinkKind::Choice));
            ties.push(("lair", "run", LinkKind::Choice));
            vec![
                act("Act one: signs", "Something is wrong here, and people have stopped going out at night.", vec![
                    scene("Shelter", "Weather or need brings them to people who are scared and won't say why."),
                    scene("The first body", "Show what it can do before they see it. What does it leave alone?"),
                ]),
                act("Act two: its ground", "They look for it, and it looks at them.", vec![
                    scene("Following the trail", "Clues to a weakness, for later. Survivors who know half of it."),
                    scene("First strike", "It comes, hurts them, and goes. Nobody should win this one."),
                ]),
                act("Act three: the lair", "Now it's them or the hunter.", vec![
                    scene("The lair", "Why it's here, and what it's guarding.").key("lair"),
                    scene("Stand and fight", "The place itself is their best weapon.").key("stand"),
                    scene("Run for it", "A chase with choices: what do they drop, and who holds the door?").key("run"),
                ]),
            ]
        }
        "siege" => vec![
            act("Act one: the first attack", "It comes out of nowhere, and it's worse than anyone thought.", vec![
                scene("Out of nowhere", "Let them save people rather than win. They should see what they're up against, and live."),
                scene("Where they'll strike next", "A prisoner, a map or a pattern."),
            ]),
            act("Act two: the second attack", "This time they're ready, or think so.", vec![
                scene("Digging in", "Walls, traps, drills and nerves. What they do now counts later.").maybe(),
                scene("The second attack", "They learn how to beat it: a weakness, a leader, a signal."),
                scene("Calling in favors", "Everyone they've ever helped. Who comes, and what does it cost?").maybe(),
            ]),
            act("Act three: the last stand", "Everything they've prepared, and everybody they've brought.", vec![
                scene("The night before", "Quiet. Give everyone somebody to talk to."),
                scene("The last stand", "Several things at once. Every ally and preparation takes one problem away."),
                scene("Counting the dead", "Who is gone, what's broken, and who is grateful."),
            ]),
        ],
        "contest" => vec![
            act("Act one: signing up", "Why they need to win.", vec![
                scene("The challenge", "A debt, a dare or an insult they can't let go."),
                scene("The others", "Three rivals: one to laugh at, one to fear, one to like."),
            ]),
            act("Act two: the games", "Each game suits somebody else in the party.", vec![
                scene("A game of strength", "Big and loud. Cheating is expected, being caught isn't."),
                scene("A game of wits", "Something silly, played for keeps."),
                scene("Foul play", "Somebody is making sure of the winner. Do they stop it, or join in?").maybe(),
            ]),
            act("Act three: the prize", "What winning really means.", vec![
                scene("The final", "Everything they've learned about their rivals pays off."),
                scene("The catch", "The prize, whoever has it, comes with a problem."),
            ]),
        ],
        "stop" => vec![
            scene("Coming into view", "What they see from the road, and what makes them stop: fuel, water, a name they know."),
            scene("In town", "Who runs it, who's afraid of them, and what news there is of the main story."),
            scene("Local trouble", "It can be settled with a gun, a tool or a talk."),
            scene("Back on the road", "What they leave behind, and what they'd find if they ever came back."),
        ],
        "side" => vec![
            scene("Somebody asks", "Two minutes of talk: what's wrong, where, and what it's worth."),
            scene("Something's wrong", "One place, one problem, and one thing the characters weren't told."),
            scene("One way or another", "Two ways it can end, and a face that remembers them for it."),
        ],
        _ => Vec::new(),
    };
    (beats, ties)
}

// ------------------------------------------------------------- campaigns

/// A quest of a shape, in a campaign.
fn quest(shape: &'static str, title: &'static str, guide: &'static str) -> Beat {
    // its scenes are filled in when it's grown
    Beat { kind: Kind::Quest, title, guide, kids: vec![Beat { key: shape, kind: Kind::Quest, ..Default::default() }], ..Default::default() }
}

fn chapter(title: &'static str, guide: &'static str, kids: Vec<Beat>) -> Beat {
    Beat { kind: Kind::Chapter, title, guide, kids, ..Default::default() }
}

fn side(title: &'static str, guide: &'static str) -> Beat {
    quest("side", title, guide).maybe()
}

fn campaign_beats(key: &str) -> (Vec<Beat>, Ties) {
    use LinkKind::{Choice, Unlocks};
    let mut ties: Ties = Vec::new();
    let beats = match key {
        "prize" => {
            ties.extend([("found", "carried", Unlocks), ("carried", "kept", Unlocks)]);
            vec![
                chapter("Part one: finding out", "Strangers become a party, and learn that the prize exists.", vec![
                    quest("job", "A dangerous secret", "Throw them together in a tight spot. By the end they know what the prize is, and that somebody else wants it.").key("found").major().at(0),
                ]),
                chapter("Part two: the way there", "The wasteland, night by night. They get to know each other, and whoever travels with them.", vec![
                    quest("stop", "Across the ruins", "Camps, scavenging, animals and bad weather. Teach one new part of the rules in each scene.").key("carried").at(1),
                    side("Something by the road", "Worth stopping for, but nobody has to."),
                ]),
                chapter("Part three: the prize", "Everyone who wants it is here.", vec![
                    quest("sides", "What it's for", "Who can be trusted, and what should be done with it? Using it should cost them something.").key("kept").major().at(2),
                ]),
            ]
        }
        "storm" => {
            ties.extend([
                ("first", "second", Unlocks), ("first", "s1", Unlocks), ("first", "s2", Unlocks), ("first", "s3", Unlocks), ("first", "s4", Unlocks),
                ("second", "third", Unlocks), ("second", "s5", Unlocks), ("third", "war", Unlocks),
                ("war", "beyond", Unlocks), ("beyond", "last", Unlocks),
            ]);
            vec![
                chapter("Chapter one: an open country", "They arrive with nothing, make friends, and keep running into signs of something bigger. Wide open; the main quests wait until they're ready.", vec![
                    quest("job", "A place to stay", "A first job that gets them through a gate. Somebody in it belongs to the coming storm.").key("first").major().at(0),
                    side("Trouble at home", "In the settlement they started in. It shows the storm's effect on ordinary people.").key("s1"),
                    side("A stranger's offer", "Away from home, with a chance to make a friend for later.").key("s2"),
                    side("The next town over", "A second settlement, with its own way of doing things.").key("s3"),
                    side("Something in the dark", "A fight, for those who want one.").key("s4"),
                    quest("site", "The first clash", "They meet the enemy's people face to face. Not all of them agree with their leader.").key("second").major().at(2),
                    side("An old friend's trouble", "Somebody they helped before is in deeper now.").key("s5"),
                    side("Who's paying for this", "Follow the money or the supplies, to a hint about the enemy's plan."),
                    quest("site", "The turning point", "Something everybody needs, and the enemy comes for it. It ends in open war.").key("third").major().at(5),
                ]),
                chapter("Chapter two: the war", "Battles in places they care about, with time to prepare in between.", vec![
                    quest("siege", "The war comes to them", "Put each battle in a settlement they know. Those they've helped, help them now.").key("war").major().at(6),
                    side("Bigger guns", "An old place with something that could turn the tide."),
                    side("Knowing the enemy", "How it's done, and how to undo it: a teacher, a defector, a code."),
                    side("One night off", "Cards, a wedding, a bad idea. Let them breathe."),
                ]),
                chapter("Chapter three: beyond", "To the enemy's own ground. Tell the players there's no coming back until it's done.", vec![
                    quest("stop", "The worst road", "The land itself is against them. At the end of it, one last safe place.").key("beyond").major().at(11),
                    side("Somebody they've wronged", "In the last safe place, a result of something they did."),
                    side("The leader's past", "Someone who knew the enemy before. It gives them something to say at the end."),
                    quest("site", "The heart of the storm", "The truth about the plan, and an offer that's worth thinking about. Accept, fight or flee: each needs an ending.").key("last").major().at(14),
                ]),
            ]
        }
        "road" => {
            ties.extend([
                ("open", "rumble", Unlocks), ("rumble", "source", Unlocks), ("open", "t1", Unlocks), ("rumble", "t3", Unlocks),
                ("source", "north", Choice), ("source", "south", Choice),
                ("north", "n1", Unlocks), ("n1", "n2", Unlocks), ("south", "o1", Unlocks), ("o1", "o2", Unlocks),
                ("n2", "meet", Unlocks), ("o2", "meet", Unlocks),
                ("meet", "city", Unlocks), ("city", "catch", Unlocks), ("catch", "gate", Unlocks), ("gate", "end", Unlocks),
            ]);
            vec![
                chapter("Chapter one: the town", "One town with several powers in it. Small jobs, big personalities, and a problem on the roads outside.", vec![
                    quest("job", "The first job", "A small job that goes wrong in public. By the end everyone in town knows their faces, and those who run it want a word.").key("open").major().at(0),
                    side("Street trouble", "A crowd, an injustice, and no law in sight.").key("t1"),
                    side("Too good to be true", "A con. Falling for it should be fun, and getting even more so."),
                    side("A neighbor in need", "Just outside town."),
                    quest("job", "Closer to the truth", "What they've heard so far doesn't add up. Somebody gains from the wrong story.").key("rumble").at(2),
                    side("Family business", "Work for one of the town's powers. The others will hear of it.").key("t3"),
                    side("The old mine, the old mill", "A place, a rumor and a surprise."),
                    side("A favor returned", "Somebody from the first quests has a job, or a warning."),
                    quest("siege", "The town's worst day", "The trouble comes to a head, here. At the end there's a clue that points far away.").key("source").major().at(5),
                ]),
                chapter("Chapter two: two roads", "They pick one. Give both a reason to be picked, and let news of the other reach them.", vec![
                    quest("stop", "The first road", "A backer pays for this one. What do they want in return?").key("north").at(6),
                    quest("sides", "First road: an old grudge", "The weapons, the money or the lies have got here before them.").key("n1").at(7),
                    quest("hunted", "First road: nobody stops here", "A place that everybody else drives past.").key("n2").at(9),
                    quest("stop", "The second road", "Nobody pays for this one, but people need them.").key("south").at(6),
                    quest("sides", "Second road: a divided town", "Newcomers and old-timers, one gate between them.").key("o1").at(7),
                    quest("contest", "Second road: the crossing", "The only way on belongs to somebody with a sense of humor.").key("o2").at(9),
                    quest("job", "Where the roads meet", "Whoever is behind it has a friend in charge here. The answers cost something.").key("meet").major().at(10),
                ]),
                chapter("Chapter three: the big city", "Bright lights, old friends, and the last of the clock.", vec![
                    quest("stop", "Asking around", "Everyone here knows something and wants something.").key("city").at(12),
                    side("An old feud", "It'll end badly by itself. Will they get involved?"),
                    side("An embarrassing problem", "Somebody important needs it solved, quietly."),
                    quest("hunted", "On the move", "Somebody they need to catch is catching up with them, too.").key("catch").major().at(13),
                    quest("site", "The way in", "A place that was built to keep people out.").key("gate").at(14),
                    quest("job", "Against the clock", "The one behind it all, with the time run out. What becomes of what they built here?").key("end").major().at(15),
                ]),
            ]
        }
        "tales" => vec![chapter("Tales", "Each stands on its own. For a thread, use one of these: the same quest-giver, a symbol that turns up every time, or a debt that keeps growing.", vec![
            quest("job", "The first tale", "Something simple, with a strong place and one good villain.").at(0),
            quest("sides", "The second tale", "Two groups, one secret.").at(2),
            quest("hunted", "The third tale", "Something out there. Change the mood: this one is scary.").at(4),
            quest("contest", "The fourth tale", "This one is silly. They've earned it.").at(5),
            quest("site", "The fifth tale", "One big place. If there's a thread, it ends here.").major().at(6),
        ])],
        _ => vec![chapter("Chapter one", "", vec![quest("blank", "A new quest", "")])],
    };
    (beats, ties)
}

// ---------------------------------------------------------------- growing

struct Grower<'a> {
    o: &'a mut Outline,
    id: &'a mut dyn FnMut() -> String,
    /// Level for a number of levels above the start.
    level: &'a dyn Fn(i64) -> i64,
}

impl Grower<'_> {
    /// Adds a beat, and returns the ids of those with a key.
    fn grow(&mut self, b: &Beat, parent: Option<&str>, sort: i64) -> (String, Vec<(&'static str, String)>) {
        let mut n = Node::new((self.id)(), b.kind, b.title);
        n.parent = parent.map(str::to_string);
        n.sort = sort;
        n.guide = b.guide.to_string();
        n.optional = b.optional;
        n.major = b.major;
        // main quests are the usual milestones
        n.milestone = b.milestone || (b.kind == Kind::Quest && !b.optional);
        n.level = b.level.map(|l| (self.level)(l));
        let id = n.id.clone();
        self.o.nodes.push(n);
        let mut keys = Vec::new();
        if !b.key.is_empty() {
            keys.push((b.key, id.clone()));
        }
        for (i, k) in b.kids.iter().enumerate() {
            if k.kind == Kind::Quest && b.kind == Kind::Quest {
                self.fill(k.key, &id);
            } else {
                keys.extend(self.grow(k, Some(&id), i as i64).1);
            }
        }
        (id, keys)
    }

    /// The acts and scenes of a quest shape.
    fn fill(&mut self, shape: &str, quest: &str) {
        let (beats, ties) = quest_beats(shape);
        let first = self.o.next_sort(Some(quest));
        let mut keys = Vec::new();
        for (i, b) in beats.iter().enumerate() {
            keys.extend(self.grow(b, Some(quest), first + i as i64).1);
        }
        self.tie(&ties, &keys);
    }

    fn tie(&mut self, ties: &Ties, keys: &[(&'static str, String)]) {
        let find = |k: &str| keys.iter().find(|(key, _)| *key == k).map(|(_, id)| id.clone());
        for (from, to, kind) in ties {
            if let (Some(from), Some(to)) = (find(from), find(to)) {
                let id = (self.id)();
                self.o.links.push(Link { id, from, to, kind: *kind, ..Default::default() });
            }
        }
    }
}

/// A new campaign of this shape. The quests' levels start at the campaign's
/// own, and stretch or shrink to its last level when it has one.
pub fn start(campaign: Campaign, new_id: &mut dyn FnMut() -> String) -> Outline {
    let key = campaign.template.clone();
    let (first, last) = (campaign.start_level.max(1), campaign.end_level);
    let (beats, ties) = campaign_beats(&key);
    let usual = campaign_shape(&key).map_or(0, |s| s.levels).max(1);
    let level = move |up: i64| match last {
        Some(l) if l > first => first + (up * (l - first) + usual / 2) / usual,
        _ => first + up,
    };
    let mut o = Outline { campaign, ..Default::default() };
    let mut g = Grower { o: &mut o, id: new_id, level: &level };
    let mut keys = Vec::new();
    for (i, b) in beats.iter().enumerate() {
        keys.extend(g.grow(b, None, i as i64).1);
    }
    g.tie(&ties, &keys);
    o
}

/// Adds a quest of this shape to a chapter, and returns its id.
pub fn add_quest(o: &mut Outline, chapter: Option<&str>, shape: &str, side: bool, new_id: &mut dyn FnMut() -> String) -> String {
    let title = quest_shape(shape).map_or("A new quest", |s| if s.key == "blank" { "A new quest" } else { s.label });
    let mut n = Node::new(new_id(), Kind::Quest, title);
    n.parent = chapter.map(str::to_string);
    n.sort = o.next_sort(chapter);
    n.optional = side;
    n.milestone = !side;
    let id = n.id.clone();
    o.nodes.push(n);
    Grower { o, id: new_id, level: &|l| l }.fill(shape, &id);
    id
}

/// Side quests that make up for a gap, right before what they're needed for
/// (at the end of the last chapter for the end of the campaign). Their fights
/// are average ones, still to be decided. Returns the quests' ids; none when
/// there's nowhere to put them.
pub fn fill_gap(o: &mut Outline, gap: &Gap, new_id: &mut dyn FnMut() -> String) -> Vec<String> {
    if gap.short <= 0 {
        return Vec::new();
    }
    let chapters: Vec<String> = o.children(None).iter().filter(|n| n.kind == Kind::Chapter).map(|n| n.id.clone()).collect();
    let quest = gap.node.as_deref().and_then(|id| o.lineage(id).into_iter().find(|n| n.kind == Kind::Quest).cloned());
    let (parent, sort) = match (&quest, &gap.node) {
        (Some(q), _) => (q.parent.clone(), q.sort),
        // a chapter: at the end of the one before
        (None, Some(id)) => match chapters.iter().position(|c| c == id) {
            Some(k) if k > 0 => (Some(chapters[k - 1].clone()), o.next_sort(Some(&chapters[k - 1]))),
            _ => return Vec::new(),
        },
        (None, None) => (chapters.last().cloned(), o.next_sort(chapters.last().map(String::as_str))),
    };
    let (level, pcs) = (gap.have, o.campaign.characters.max(1));
    let (quests, fights) = side_quests_for(gap.short, level, pcs);
    for n in o.nodes.iter_mut().filter(|n| n.parent == parent && n.sort >= sort) {
        n.sort += quests;
    }
    // on the same path: available after whatever unlocks what they're for
    let after: Vec<String> = quest
        .iter()
        .flat_map(|q| o.links.iter().filter(|l| l.to == q.id && l.kind == LinkKind::Unlocks))
        .map(|l| l.from.clone())
        .collect();
    let mut made = Vec::new();
    for k in 0..quests {
        let id = add_quest(o, parent.as_deref(), "side", true, new_id);
        o.node_mut(&id).expect("just added").sort = sort + k;
        while (o.children(Some(&id)).len() as i64) < fights {
            let mut n = Node::new(new_id(), Kind::Scene, "Another fight");
            (n.parent, n.sort) = (Some(id.clone()), o.next_sort(Some(&id)));
            o.nodes.push(n);
        }
        // the later scenes are the likelier fights
        let scenes: Vec<String> = o.children(Some(&id)).iter().rev().take(fights as usize).map(|n| n.id.clone()).collect();
        for s in scenes {
            let foe = Foe { name: "enemies to be decided".into(), level, xp: xp_budget(level, 1), count: pcs, ..Default::default() };
            o.node_mut(&s).expect("just listed").fight.foes.push(foe);
        }
        for from in &after {
            o.links.push(Link { id: new_id(), from: from.clone(), to: id.clone(), ..Default::default() });
        }
        made.push(id);
    }
    made
}

/// A copy of a node and everything in it, right after it. Links inside it
/// are copied too; what happened to it isn't.
pub fn duplicate(o: &mut Outline, id: &str, new_id: &mut dyn FnMut() -> String) -> Option<String> {
    let first = o.node(id)?.clone();
    let old = o.subtree(id);
    let ids: Vec<(String, String)> = old.iter().map(|i| (i.clone(), new_id())).collect();
    let new = |i: &str| ids.iter().find(|(o, _)| o == i).map(|(_, n)| n.clone());
    for n in o.nodes.iter_mut().filter(|n| n.parent == first.parent && n.sort > first.sort) {
        n.sort += 1;
    }
    for i in &old {
        let mut n = o.node(i)?.clone();
        n.id = new(i)?;
        if i == id {
            n.sort += 1;
            n.title.push_str(" (copy)");
        } else {
            n.parent = n.parent.as_deref().and_then(new);
        }
        n.status = Default::default();
        n.place = None;
        o.nodes.push(n);
    }
    for l in o.links.clone() {
        if let (Some(from), Some(to)) = (new(&l.from), new(&l.to)) {
            o.links.push(Link { id: new_id(), from, to, ..l });
        }
    }
    new(id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn counter() -> impl FnMut() -> String {
        let mut n = 0;
        move || {
            n += 1;
            format!("id{n}")
        }
    }

    pub(crate) fn sample(key: &str, start_level: i64, end_level: Option<i64>) -> Outline {
        start(Campaign { template: key.into(), start_level, end_level, ..Default::default() }, &mut counter())
    }

    #[test]
    fn every_shape_builds_whole() {
        for s in CAMPAIGNS {
            let o = sample(s.key, 1, None);
            let (beats, ties) = campaign_beats(s.key);
            assert_eq!(o.children(None).len(), beats.len(), "{}", s.key);
            // every tie found both its ends
            let own = o.links.iter().filter(|l| o.node(&l.from).unwrap().kind == Kind::Quest).count();
            assert_eq!(own, ties.len(), "{}", s.key);
            for n in &o.nodes {
                assert!(n.parent.as_deref().is_none_or(|p| o.node(p).unwrap().kind.holds().contains(&n.kind)), "{} in {}", n.title, s.key);
                assert!(!n.title.is_empty());
            }
            let deepest = o.nodes.iter().filter_map(|n| n.level).max().unwrap_or(1);
            assert!(deepest <= 1 + s.levels, "{}: {deepest}", s.key);
        }
        for s in QUESTS {
            let mut o = sample("blank", 1, None);
            let mut id = counter();
            let id = add_quest(&mut o, None, s.key, true, &mut || format!("new{}", id()));
            let (beats, ties) = quest_beats(s.key);
            assert_eq!(o.children(Some(&id)).len(), beats.len(), "{}", s.key);
            assert_eq!(o.links.len(), ties.len(), "{}", s.key);
        }
    }

    #[test]
    fn nothing_in_a_shape_is_out_of_reach() {
        for s in CAMPAIGNS {
            let o = sample(s.key, 1, None);
            let p = super::super::pacing::pace(&o, None);
            assert_eq!(p.at.len(), o.nodes.len(), "{}", s.key);
            let left_out = o.children(None).iter().flat_map(|c| o.children(Some(&c.id))).filter(|q| !p.at[&q.id].counted).count();
            // the road not taken
            assert_eq!(left_out, if s.key == "road" { 3 } else { 0 }, "{}", s.key);
        }
    }

    #[test]
    fn levels_fit_the_campaign() {
        let o = sample("storm", 5, None);
        let levels = |o: &Outline| o.nodes.iter().filter_map(|n| n.level).collect::<Vec<_>>();
        assert_eq!(levels(&o), [5, 7, 10, 11, 16, 19]);
        let o = sample("storm", 1, Some(9));
        assert_eq!(levels(&o), [1, 2, 4, 4, 7, 8]);
    }

    #[test]
    fn filled_gaps_are_gone() {
        use super::super::pacing::pace;
        for s in CAMPAIGNS {
            for (start, end) in [(1, None), (4, Some(9))] {
                let mut o = sample(s.key, start, end);
                let mut n = 0;
                let mut id = || {
                    n += 1;
                    format!("new{n}")
                };
                for _ in 0..40 {
                    let p = pace(&o, None);
                    let Some(gap) = p.gaps.iter().find(|g| !g.over) else { break };
                    assert!(!fill_gap(&mut o, gap, &mut id).is_empty(), "{}: {gap:?}", s.key);
                    let again = pace(&o, None);
                    assert!(!again.gaps.iter().any(|g| !g.over && g.node == gap.node), "{}: {gap:?} is still there", s.key);
                }
                assert!(pace(&o, None).gaps.iter().all(|g| g.over), "{}", s.key);
            }
        }
    }

    #[test]
    fn filling_the_other_road_leaves_this_one_alone() {
        use super::super::pacing::pace;
        let mut o = sample("road", 1, None);
        let far = o.nodes.iter().find(|n| n.title == "Second road: the crossing").unwrap().id.clone();
        o.node_mut(&far).unwrap().level = Some(20);
        let p = pace(&o, None);
        let gap = p.gaps.iter().find(|g| g.node.as_ref() == Some(&far)).unwrap();
        let mut n = 0;
        let made = fill_gap(&mut o, gap, &mut || {
            n += 1;
            format!("new{n}")
        });
        let after = pace(&o, None);
        assert!(!made.is_empty() && made.iter().all(|m| !after.at[m].counted));
        assert_eq!(after.end.xp, p.end.xp);
    }

    #[test]
    fn copies_stand_on_their_own() {
        let mut o = sample("blank", 1, None);
        let mut id = counter();
        let mut next = move || format!("new{}", id());
        let q = add_quest(&mut o, None, "hunted", false, &mut next);
        let before = (o.nodes.len(), o.links.len());
        let size = o.subtree(&q).len();
        let copy = duplicate(&mut o, &q, &mut next).unwrap();
        assert_eq!((o.nodes.len(), o.links.len()), (before.0 + size, before.1 + 2));
        assert_eq!(o.subtree(&copy).len(), size);
        assert_eq!(o.node(&copy).unwrap().sort, o.node(&q).unwrap().sort + 1);
        o.remove(&copy);
        assert_eq!((o.nodes.len(), o.links.len()), before);
    }
}
