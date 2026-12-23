//! The questions the framework asks about each part of a campaign. Our own
//! words; the examples are places in the books to see it done.

use super::model::Kind;

/// A book (`sourcebooks.id`; the app's own numbers from 100) and its printed
/// page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Example {
    pub book: i64,
    pub page: i64,
    /// What's there: "a trigger tied to reputation".
    pub what: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub key: &'static str,
    pub label: &'static str,
    pub question: &'static str,
    /// More to go on, when they ask for it.
    pub hint: &'static str,
    pub examples: &'static [Example],
    /// The table in `ideas` that suggests an answer.
    pub idea: Option<&'static str>,
    /// `check` mentions it when it's empty.
    pub needed: bool,
}

pub const CORE: i64 = 1;
pub const WINTER: i64 = 5;
pub const FLUSH: i64 = 7;
pub const TALES: i64 = 14;
pub const ABYSS: i64 = 15;
pub const VISIT: i64 = 16;
pub const STARTER: i64 = 101;

const fn see(book: i64, page: i64, what: &'static str) -> Example {
    Example { book, page, what }
}

const fn slot(key: &'static str, label: &'static str, question: &'static str, hint: &'static str, examples: &'static [Example]) -> Slot {
    Slot { key, label, question, hint, examples, idea: None, needed: false }
}

const fn ideas(s: Slot, table: &'static str) -> Slot {
    Slot { idea: Some(table), ..s }
}

const fn needed(s: Slot) -> Slot {
    Slot { needed: true, ..s }
}

pub const CAMPAIGN: &[Slot] = &[
    needed(slot("premise", "premise", "In two or three sentences, what is this campaign about?", "Say what is wrong with this corner of the wasteland and why the characters end up in the middle of it.", &[see(FLUSH, 4, "a premise and its conflict"), see(STARTER, 5, "three linked parts at a glance")])),
    slot("theme", "theme", "What idea keeps coming back?", "One or two are plenty. Side quests can show the same idea on a smaller scale.", &[see(WINTER, 7, "choice and consequence"), see(FLUSH, 4, "escalation")]),
    slot("region", "region", "Where does it happen, and what is that place like right now?", "Season, weather, trade, who holds the roads. What does daily life cost here?", &[see(WINTER, 54, "a region at a glance"), see(FLUSH, 56, "another")]),
    ideas(needed(slot("antagonist", "antagonist", "Who or what is behind the trouble, and why do they believe they're right?", "The best ones have a reason the players could almost agree with.", &[see(FLUSH, 4, "a goal, and what's wrong with it")])), "motive"),
    needed(slot("agenda", "their plan", "What are they doing, step by step, whether or not the characters show up?", "Three to five steps, each one visible to ordinary people. They make good news to hear on the road.", &[see(WINTER, 8, "a plan that moves chapter by chapter")])),
    needed(slot("unopposed", "if nobody stops them", "What does the region look like if they get their way?", "", &[see(FLUSH, 6, "what happens at the deadline")])),
    slot("deadline", "the clock", "Is there a date by which it has to be settled? How do the players learn about it?", "Tell them plainly. One clock at a time, and room to breathe between them.", &[see(FLUSH, 6, "times and deadlines")]),
    slot("factions", "factions", "Which factions care, what does each want, and which could the party side with?", "Two that can't both be satisfied are worth more than five in the background.", &[see(WINTER, 54, "key factions")]),
    slot("why_us", "why these characters", "Why do these characters stay involved after the first job?", "Tie at least one thread to each character's past, and give the party a place worth coming back to.", &[see(FLUSH, 5, "putting a team together")]),
    slot("session_zero", "before the first session", "What should the players know and agree on before you start?", "Tone, what's off the table, which skills will matter, how characters level up.", &[see(CORE, 318, "session zero")]),
    slot("epilogue", "endings", "What are the two or three ways this could end, and what comes after each?", "They'll surprise you. Endings are for knowing what their choices were worth.", &[see(WINTER, 236, "quests for afterwards"), see(FLUSH, 228, "what's left behind")]),
];

pub const CHAPTER: &[Slot] = &[
    needed(slot("purpose", "purpose", "What changes between the start and the end of this chapter?", "What do the characters know, or have, that they didn't before?", &[see(WINTER, 158, "running a chapter"), see(FLUSH, 124, "another")])),
    slot("freedom", "open or narrow", "How freely can they wander here, and what pulls them back to the main story?", "It works well to open wide and narrow towards the end.", &[see(WINTER, 52, "a wide chapter that narrows"), see(FLUSH, 6, "quests in any order")]),
    slot("base", "home base", "Where do they rest, trade and hear news? Who would they miss?", "Threaten it now and then. Not every time.", &[see(WINTER, 53, "a home base")]),
    slot("milestones", "milestones", "What would deserve a level here, apart from finishing quests?", "Used when levels come from milestones; good to know either way.", &[see(WINTER, 53, "milestones"), see(FLUSH, 126, "another list")]),
    slot("early", "too far, too soon", "What do you do when they get ahead of themselves, or leave the map?", "A rumor, a better-paid job, a road that's closed. Or let them get bloodied and run.", &[see(FLUSH, 6, "steering without walls")]),
    slot("meanwhile", "meanwhile", "What does the antagonist do during this chapter?", "Pick a step of their plan and decide how word of it gets around.", &[]),
    slot("no_return", "point of no return", "Is there a moment after which they can't go back? How will they know?", "Say it out loud before they cross it, so they can finish what they started.", &[see(WINTER, 158, "telling the players"), see(WINTER, 190, "again, later")]),
];

pub const QUEST: &[Slot] = &[
    ideas(needed(slot("goal", "goal", "What has to be done? Kill, fetch, talk, or make something work?", "One clear goal. Combine two once the players know their way around.", &[see(CORE, 324, "kinds of quest")])), "goal"),
    needed(slot("trigger", "when it starts", "What makes this quest available, and where are the characters when it finds them?", "After another quest, on reaching a place, at a certain reputation, or simply the next time they rest.", &[see(WINTER, 106, "a trigger tied to reputation"), see(WINTER, 65, "after enough side quests"), see(FLUSH, 75, "another")])),
    ideas(slot("giver", "quest-giver", "Who asks, and what do they want for themselves?", "A radio call or a note works too, but a person is easier to care about.", &[see(CORE, 325, "making a quest-giver")]), "giver"),
    slot("why_not", "why not do it themselves", "Why does it have to be the characters?", "Somebody at the table will ask.", &[see(CORE, 325, "questions for a quest-giver")]),
    slot("manner", "how they come across", "What would you do with your voice or hands to play them?", "One habit is enough.", &[]),
    slot("hooks", "other ways in", "How else could the characters come across this?", "One for those who are paid, one for those who care, one for those who stumble over it.", &[see(TALES, 4, "several ways in"), see(ABYSS, 4, "more"), see(TALES, 47, "more")]),
    ideas(slot("twist", "twist", "What turns out to be different from what they were told?", "It should make sense when they look back. Challenge them, don't catch them out.", &[see(CORE, 327, "twists")]), "twist"),
    ideas(needed(slot("decision", "the big decision", "What do they have to choose between, and why is each way tempting?", "Make what's at stake clear before they choose. Every way should pay something.", &[see(CORE, 327, "the big decision"), see(TALES, 40, "an example"), see(TALES, 59, "another")])), "dilemma"),
    needed(slot("outcomes", "outcomes", "For each choice, one line: what happens right away?", "One line for each choice. Add one for walking away, and one for failing.", &[see(TALES, 22, "endings for each choice"), see(FLUSH, 103, "another")])),
    ideas(needed(slot("rewards", "rewards", "What do they get: caps, gear, reputation, a place, a friend?", "10 to 25 caps each is usual for a quest. Vary the gear, so that it isn't always the same character's turn. XP is worked out for you.", &[see(CORE, 328, "rewards")])), "reward"),
    needed(slot("fallout", "fallout", "A week later, who has noticed? What has changed, or got worse?", "This is where the next quest comes from.", &[see(TALES, 22, "what follows"), see(TALES, 44, "more"), see(FLUSH, 199, "when they don't step in"), see(VISIT, 39, "more")])),
    slot("gm_ap", "your action points", "How many action points do you start with?", "The books give 2 for each character in a main quest and 1 in a side quest.", &[see(WINTER, 56, "a main quest"), see(WINTER, 106, "a side quest")]),
];

pub const ACT: &[Slot] = &[
    needed(slot("aims", "aims", "What can the characters get done in this act? List two to four things.", "Aims, not steps: leave the how to them.", &[see(TALES, 12, "aims for an act"), see(VISIT, 3, "another set"), see(STARTER, 6, "another")])),
    slot("turn", "how it ends", "What makes it impossible to go on as before?", "", &[]),
];

pub const SCENE: &[Slot] = &[
    needed(slot("happens", "what happens", "What is going on when they arrive, and what do they notice first?", "Two or three details: a sound, a smell, something that moves.", &[])),
    ideas(slot("place", "place", "Where is it, and what can be used, climbed, broken or hidden behind?", "Zones, cover and a height or two make a fight worth remembering.", &[see(FLUSH, 41, "places to fight in"), see(WINTER, 45, "preparing the zones")]), "place"),
    slot("who", "who's there", "Who is here, what do they want, and what would change their mind?", "", &[]),
    slot("learn", "what they can find out", "What can they learn here, and what's a second way to learn it?", "Never hide what they need behind a single roll.", &[see(WINTER, 106, "things that come up when talking")]),
    slot("tests", "tests", "Which tests come up, how hard are they, and what happens if they fail?", "Failure should cost something, not stop the story.", &[]),
    slot("stakes", "what the fight is about", "If it comes to a fight, what does each side want besides winning?", "Getting away, getting past, stopping something in time. Then losing the fight isn't losing the game.", &[see(FLUSH, 39, "goals other than killing")]),
    slot("without", "without a fight", "How could they get past this by talking, sneaking or tinkering?", "It's worth the same XP.", &[see(CORE, 334, "overcoming enemies"), see(FLUSH, 40, "going unnoticed")]),
    slot("loot", "what's to be found", "What can they take away from here?", "", &[]),
    slot("what_if", "what if they...", "What's the likeliest way they'll wreck this, and what then?", "Kill the one who hired them, leave, or do it all backwards.", &[see(VISIT, 7, "when they attack the quest-giver")]),
];

pub fn slots_of(kind: Kind) -> &'static [Slot] {
    match kind {
        Kind::Chapter => CHAPTER,
        Kind::Quest => QUEST,
        Kind::Act => ACT,
        Kind::Scene => SCENE,
    }
}

/// Every slot there is, the campaign's own first.
pub fn all() -> impl Iterator<Item = &'static Slot> {
    [CAMPAIGN, CHAPTER, QUEST, ACT, SCENE].into_iter().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_ideas_exist() {
        for list in [CAMPAIGN, CHAPTER, QUEST, ACT, SCENE] {
            for (i, s) in list.iter().enumerate() {
                assert!(list[..i].iter().all(|o| o.key != s.key), "{}", s.key);
                assert!(s.question.ends_with('?') || s.question.ends_with('.'), "{}", s.key);
                if let Some(t) = s.idea {
                    assert!(super::super::ideas::table(t).is_some(), "no ideas for {t}");
                }
            }
        }
    }
}
