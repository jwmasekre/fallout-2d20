//! Host and player on one machine, each with their own copy of the real
//! database: `FALLOUT_DB=path cargo test -p fallout_net -- --ignored`.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use fallout_core::store::{Stock, StoreKind, StoreSize};
use fallout_db::{fingerprint, migrate, AskState, Db, Deal, Gift, ItemAsk, ItemKind, NpcRole, PartyNpc, Store, NIL_ID};
use fallout_net::{changed_after, discover, generation, Host, Session};
use tokio::runtime::Runtime;

fn temp_copy(name: &str) -> PathBuf {
    let src = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB to the path of fallout_2d20.db");
    let dst = std::env::temp_dir().join(format!("fallout_net_test_{name}.db"));
    for side in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{side}", dst.display()));
    }
    std::fs::copy(src, &dst).expect("copy db");
    dst
}

fn open(rt: &Runtime, name: &str) -> Db {
    let path = temp_copy(name);
    rt.block_on(async {
        migrate(&path).await.unwrap();
        Db::open(&path).await.unwrap()
    })
}

#[test]
#[ignore]
fn host_and_player_stay_in_step() {
    let rt = Runtime::new().unwrap();
    let gm = open(&rt, "gm");
    let pc = open(&rt, "player");
    // the player's machine has none of the host's characters
    for c in rt.block_on(pc.list_characters()).unwrap() {
        rt.block_on(pc.delete_character(&c.id)).unwrap();
    }

    // a party whose player has a character
    let parties = rt.block_on(gm.load_parties()).unwrap();
    let chars = rt.block_on(gm.list_characters()).unwrap();
    let (party, owner) = parties
        .iter()
        .filter(|p| p.id != NIL_ID)
        .find_map(|p| chars.iter().find(|c| c.party_id == p.id && c.player_id != NIL_ID).map(|c| (p.clone(), c.player_id.clone())))
        .expect("a party character with a player");
    let theirs: Vec<String> = chars.iter().filter(|c| c.party_id == party.id && c.player_id == owner).map(|c| c.id.clone()).collect();

    let host = Host::start(&rt, gm.clone(), "gm-pc", 0, 0).unwrap();
    host.set_hosted(&party.id, &party.name, true);
    let (code, port, udp) = {
        let s = host.state.lock().unwrap();
        (s.hosted[0].code.clone(), s.port, s.udp_port)
    };

    // discovery (asked directly: broadcasts may not come back here)
    let found = discover(&rt, Duration::from_millis(800), &[SocketAddr::from((Ipv4Addr::LOCALHOST, udp))]).unwrap();
    let f = found.iter().find(|f| f.addr.port() == port).expect("the host answers");
    assert_eq!(f.announce.parties[0].name, party.name);
    assert_eq!(f.announce.host, "gm-pc");
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    // or by address, when discovery doesn't get through
    let direct = fallout_net::ask_address(&rt, &format!("127.0.0.1:{port}")).unwrap();
    assert_eq!(direct.announce.parties[0].id, party.id);
    assert_eq!(direct.addr, addr);
    assert!(fallout_net::ask_address(&rt, "127.0.0.1:1").is_err());

    // another version is told which each side has, and so is the GM
    {
        use std::io::{BufRead, Write};
        let mut old = std::net::TcpStream::connect(addr).unwrap();
        let req = fallout_net::Request::Join { version: "1.2.3".into(), party_id: party.id.clone(), code: code.clone() };
        writeln!(old, "{}", serde_json::to_string(&req).unwrap()).unwrap();
        let mut answer = String::new();
        std::io::BufReader::new(old).read_line(&mut answer).unwrap();
        let now = fallout_net::app_version();
        assert!(answer.contains(&format!("the host has version {now}, you have version 1.2.3: update this app to {now}")), "{answer}");
        let s = host.state.lock().unwrap();
        assert!(s.sessions.is_empty());
        assert!(s.log.iter().any(|l| l.contains(&format!("127.0.0.1 couldn't join: they have version 1.2.3, you have {now}"))), "{:?}", s.log);
    }

    // join: the code matters
    assert!(Session::join(&rt, pc.clone(), addr, &party.id, "WRONG1").is_err());
    let mut s = Session::join(&rt, pc.clone(), addr, &party.id, &code.to_lowercase()).unwrap();
    s.new_player(&rt, "Newcomer").unwrap();
    assert!(s.lock().players.iter().any(|p| p.name == "Newcomer"));
    s.choose(&rt, &owner).unwrap();
    assert!(s.lock().error.is_none(), "{:?}", s.lock().error);

    // their characters are copied here, under a local player and party
    let status = s.lock().status.clone().unwrap();
    assert_eq!(status.characters.len(), theirs.len());
    assert!(!status.cards.is_empty());
    for id in &theirs {
        let local = rt.block_on(pc.load_character(id)).unwrap();
        let remote = rt.block_on(gm.load_character(id)).unwrap();
        assert_eq!(fingerprint(&local), fingerprint(&remote));
        assert_ne!(local.party_id, NIL_ID);
    }
    let id = theirs[0].clone();

    // the player changes something: it reaches the host
    rt.block_on(pc.set_notes(&id, "written by the player")).unwrap();
    s.sync_now(&rt);
    assert_eq!(rt.block_on(gm.load_character(&id)).unwrap().notes, "written by the player");

    // the party's action points reach the player's copy of the party; the
    // GM's own pool does not
    rt.block_on(gm.set_party_ap(&party.id, 4, 3)).unwrap();
    s.sync_now(&rt);
    let mirrored = rt.block_on(pc.load_character(&id)).unwrap().party_id;
    assert_eq!(rt.block_on(pc.load_party_ap(&mirrored)).unwrap(), (4, 0));

    // the party's sourcebooks are the GM's choice, on the player's copy too
    let books = rt.block_on(gm.party_sourcebooks(&party.id)).unwrap();
    assert_eq!(rt.block_on(pc.party_sourcebooks(&mirrored)).unwrap(), books);
    rt.block_on(gm.set_party_sourcebooks(&party.id, &[1])).unwrap();
    s.sync_now(&rt);
    assert_eq!(rt.block_on(pc.party_sourcebooks(&mirrored)).unwrap(), [1]);
    rt.block_on(gm.set_party_sourcebooks(&party.id, &books)).unwrap();

    // the GM changes something: it reaches the player
    let g = generation();
    rt.block_on(gm.set_current_health(&id, 1)).unwrap();
    s.sync_now(&rt);
    assert_eq!(rt.block_on(pc.load_character(&id)).unwrap().current_health, 1);
    assert!(changed_after(&id, g));

    // both at once: the GM's copy wins
    rt.block_on(gm.set_current_health(&id, 2)).unwrap();
    rt.block_on(pc.set_notes(&id, "lost")).unwrap();
    s.sync_now(&rt);
    let local = rt.block_on(pc.load_character(&id)).unwrap();
    assert_eq!(local.current_health, 2);
    assert_eq!(local.notes, "written by the player");
    assert!(s.lock().messages.iter().any(|m| m.contains("GM's copy is kept")));

    // offline: leave, level up here, come back: the GM decides
    s.leave(&rt);
    let xp = rt.block_on(gm.load_character(&id)).unwrap().xp as i64;
    rt.block_on(pc.set_xp(&id, xp + 500)).unwrap();
    let mut s = Session::join(&rt, pc.clone(), addr, &party.id, &code).unwrap();
    s.choose(&rt, &owner).unwrap();
    assert!(rt.block_on(pc.remote_link(&id)).unwrap().unwrap().offer_pending);
    assert_eq!(rt.block_on(gm.load_character(&id)).unwrap().xp as i64, xp);
    let offer = host.state.lock().unwrap().offers.iter().find(|o| o.character_id == id).unwrap().clone();
    assert!(offer.summary.contains("xp"), "{}", offer.summary);
    let told = |host: &Host| host.offer_changes(&rt, offer.id).unwrap().into_iter().flat_map(|c| c.lines).collect::<Vec<_>>();
    assert_eq!(told(&host), [format!("xp: {xp} -> {}", xp + 500)]);
    // the GM's own change since then would be undone, and it says so
    let had = rt.block_on(gm.load_character(&id)).unwrap();
    let mut mine = had.clone();
    mine.caps += 7;
    rt.block_on(gm.replace_character(&mine)).unwrap();
    assert!(told(&host).contains(&format!("caps: {} -> {}", mine.caps, had.caps)), "{:?}", told(&host));
    rt.block_on(gm.replace_character(&had)).unwrap();
    // no trading until that's settled: accepting would undo it
    let e = s.trade(&rt, "any", &id, vec![("x".into(), 1)], vec![], "").unwrap_err();
    assert!(e.contains("offline"), "{e}");
    host.decide(&rt, offer.id, true).unwrap();
    assert!(host.offer_changes(&rt, offer.id).is_err());
    assert_eq!(rt.block_on(gm.load_character(&id)).unwrap().xp as i64, xp + 500);
    s.sync_now(&rt);
    let link = rt.block_on(pc.remote_link(&id)).unwrap().unwrap();
    assert!(!link.offer_pending);
    assert!(s.lock().messages.iter().any(|m| m.contains("accepted")));

    // a character made here joins the party
    let made = rt.block_on(pc.duplicate_character(&id)).unwrap();
    rt.block_on(pc.remove_remote_link(&made)).unwrap();
    s.upload(&rt, &made).unwrap();
    let there = rt.block_on(gm.load_character(&made)).unwrap();
    assert_eq!((there.party_id.as_str(), there.player_id.as_str()), (party.id.as_str(), owner.as_str()));
    assert!(s.upload(&rt, &made).is_err());

    // an item of the player's: nobody has it until the GM says so (8.17.0)
    let lines = rt.block_on(pc.item_lines(ItemKind::Weapon)).unwrap();
    let pistol = lines.iter().find(|l| l.name == "10mm Pistol").unwrap().id;
    let mut mine = rt.block_on(pc.item_draft(ItemKind::Weapon, pistol)).unwrap().copy();
    mine.name = "Old Faithful".into();
    s.ask_item(&rt, &ItemAsk { id: "one".into(), draft: mine.clone(), note: "from my aunt".into() }).unwrap();
    let asked = |s: &Session| s.lock().status.as_ref().unwrap().requests.clone();
    assert_eq!(asked(&s)[0].state, AskState::Waiting);
    let q = rt.block_on(gm.waiting_item_requests()).unwrap().remove(0);
    assert_eq!((q.player_id.as_str(), q.party_id.as_str(), q.note.as_str()), (owner.as_str(), party.id.as_str(), "from my aunt"));
    let gun = q.draft.id.unwrap();
    assert!(rt.block_on(pc.item_draft(ItemKind::Weapon, gun)).is_err());
    let item = fallout_db::ItemDraft { party: Some(party.id.clone()), ..q.draft };
    rt.block_on(gm.save_item(&item)).unwrap();
    rt.block_on(gm.answer_item_request("one", Some(&item), "enjoy")).unwrap();
    s.sync_now(&rt);
    assert_eq!(asked(&s)[0].state, AskState::Approved);
    assert!(s.lock().messages.iter().any(|m| m == "the GM approved Old Faithful: \"enjoy\""), "{:?}", s.lock().messages);
    // in the party's local copy only, for them to add
    let got = rt.block_on(pc.item_draft(ItemKind::Weapon, gun)).unwrap();
    assert_eq!((got.name.as_str(), got.party.as_deref()), ("Old Faithful", Some(mirrored.as_str())));
    let had = rt.block_on(gm.load_character(&id)).unwrap().weapons.len();
    rt.block_on(pc.add_weapon(&id, gun)).unwrap();
    s.sync_now(&rt);
    assert!(s.lock().error.is_none(), "{:?}", s.lock().error);
    let theirs = rt.block_on(gm.load_character(&id)).unwrap();
    assert!(theirs.weapons.len() == had + 1 && theirs.weapons.iter().any(|w| w.weapon_id == gun));
    // a surprise the GM hands out comes along with the character
    let truth = rt.block_on(gm.save_item(&fallout_db::ItemDraft { name: "The Truth".into(), ..fallout_db::ItemDraft::blank(ItemKind::Gear) })).unwrap();
    s.sync_now(&rt);
    assert!(rt.block_on(pc.item_draft(ItemKind::Gear, truth)).is_err());
    rt.block_on(gm.set_stack(&id, fallout_db::StackKind::Gear, truth, 1)).unwrap();
    s.sync_now(&rt);
    assert!(s.lock().error.is_none(), "{:?}", s.lock().error);
    assert!(rt.block_on(pc.load_character(&id)).unwrap().gear.contains(&(truth, 1)));
    // declined, and put away
    s.ask_item(&rt, &ItemAsk { id: "two".into(), draft: fallout_db::ItemDraft { name: "Nuke".into(), ..mine }, note: String::new() }).unwrap();
    rt.block_on(gm.answer_item_request("two", None, "no")).unwrap();
    s.sync_now(&rt);
    assert!(s.lock().messages.iter().any(|m| m == "the GM declined Nuke: \"no\""));
    s.drop_item(&rt, "two").unwrap();
    assert!(!asked(&s).iter().any(|q| q.id == "two"));
    // a character with something the host never heard of: it says what
    let odd = rt.block_on(pc.save_item(&fallout_db::ItemDraft { name: "Homemade".into(), ..fallout_db::ItemDraft::blank(ItemKind::Gear) })).unwrap();
    let other = rt.block_on(pc.duplicate_character(&id)).unwrap();
    rt.block_on(pc.remove_remote_link(&other)).unwrap();
    rt.block_on(pc.set_stack(&other, fallout_db::StackKind::Gear, odd, 1)).unwrap();
    let e = s.upload(&rt, &other).unwrap_err();
    assert!(e.contains("doesn't know: Homemade."), "{e}");
    // sent as it is, it's known by the same id, and the character gets in
    let own = rt.block_on(pc.item_draft(ItemKind::Gear, odd)).unwrap();
    s.ask_item(&rt, &ItemAsk { id: "three".into(), draft: own, note: String::new() }).unwrap();
    let q = rt.block_on(gm.waiting_item_requests()).unwrap().remove(0);
    assert_eq!(q.draft.id, Some(odd));
    rt.block_on(gm.save_item(&q.draft)).unwrap();
    rt.block_on(gm.answer_item_request("three", Some(&q.draft), "")).unwrap();
    s.upload(&rt, &other).unwrap();

    // a companion of theirs
    let draft = {
        let codex = rt.block_on(gm.list_npcs()).unwrap();
        let c = codex.iter().find(|n| n.kind == fallout_db::NpcKind::Creature).unwrap();
        rt.block_on(gm.npc_draft(c.kind, &c.id)).unwrap()
    };
    let npc = PartyNpc::new(&party.id, draft, None, NpcRole::Ally, Some(id.clone()));
    let (npc, _) = rt.block_on(gm.add_party_npc(npc)).unwrap();
    s.sync_now(&rt);
    let mut view = s.lock().status.clone().unwrap().companions.into_iter().find(|c| c.id == npc.id).unwrap();
    view.hp = 1;
    view.injuries.push("Head".into());
    s.companion(&rt, &view).unwrap();
    let back = rt.block_on(gm.party_npc(&npc.id)).unwrap();
    assert_eq!((back.current_health, back.injuries.clone()), (1, vec!["Head".to_string()]));

    // shopping: only stores the GM opened show, and trades wait for the GM
    let goods = rt.block_on(gm.load_goods()).unwrap();
    let stimpak = goods.list.iter().find(|g| g.name == "Stimpak").unwrap();
    let mut store = Store::new(&party.id, "Moe's Wares", StoreKind::Medical, StoreSize::Shop);
    store.caps = 100;
    store.stock = vec![Stock::of(stimpak, 5)];
    store.rev = rt.block_on(gm.save_store(&store)).unwrap();
    rt.block_on(gm.give(&id, &[Gift::Caps(1000)])).unwrap();
    s.sync_now(&rt);
    assert!(s.lock().status.as_ref().unwrap().shops.is_empty());
    // a settlement: what they could do there, and none of the GM's secrets
    let mut place = rt.block_on(gm.create_settlement(&party.id, "Farm", &(fallout_core::settlement::RUINS[0].make)())).unwrap();
    place.state.attack_in = Some(2);
    place.state.job_mut("guard").who.push(id.clone());
    rt.block_on(gm.save_settlement(&place)).unwrap();
    s.sync_now(&rt);
    let view = s.lock().status.as_ref().unwrap().settlements[0].clone();
    assert_eq!((view.name.as_str(), view.reputation.as_str(), view.tasks.len()), ("Farm", "friendly", 7));
    let guard = view.actions.iter().find(|a| a.name == "Guard").unwrap();
    assert_eq!(guard.who.len(), 1);
    assert!(!view.actions.iter().any(|a| a.name == "Tend crops"));
    assert!(!format!("{view:?}").contains("ghouls"));
    place.visible = false;
    rt.block_on(gm.save_settlement(&place)).unwrap();
    s.sync_now(&rt);
    assert!(s.lock().status.as_ref().unwrap().settlements.is_empty());
    // factions: their own characters' ranks, and nothing the GM keeps back
    let mut f = fallout_db::FactionRecord::new(&party.id, "The Railroad", fallout_core::faction::Faction::of(fallout_core::faction::known("railroad").unwrap()));
    f.state.notes = "a mole".into();
    f.state.set_own(&id, true);
    f.state.set_own("someone else", true);
    f.state.set_rank(Some(&id), "x", 3, "a test");
    rt.block_on(gm.save_faction(&f)).unwrap();
    s.sync_now(&rt);
    let view = s.lock().status.as_ref().unwrap().factions[0].clone();
    assert_eq!((view.rank, view.own.len(), view.own[0].1), (1, 1, 3));
    assert!(!format!("{view:?}").contains("mole"));
    f.visible = false;
    rt.block_on(gm.save_faction(&f)).unwrap();
    s.sync_now(&rt);
    assert!(s.lock().status.as_ref().unwrap().factions.is_empty());
    // the party's vehicles: whose, how they are and what's in them
    let car = rt.block_on(gm.vehicles()).unwrap().remove(0).vehicle;
    let mut v = rt.block_on(gm.create_party_vehicle(&party.id, "Rustbucket", car)).unwrap();
    v.state.notes = "stolen from the khans".into();
    v.state.health = 9;
    v.owner_id = Some(id.clone());
    rt.block_on(gm.save_party_vehicle(&v)).unwrap();
    let mut trunk = rt.block_on(gm.store(&v.id)).unwrap();
    trunk.stock = vec![Stock::of(stimpak, 2)];
    rt.block_on(gm.save_store(&trunk)).unwrap();
    s.sync_now(&rt);
    let view = s.lock().status.as_ref().unwrap().vehicles[0].clone();
    assert_eq!((view.name.as_str(), view.state.health, view.trunk, view.owner.is_some()), ("Rustbucket", 9, vec!["Stimpak x2".to_string()], true));
    assert!(view.state.notes.is_empty());
    // the trunk isn't a store to players
    assert!(s.lock().status.as_ref().unwrap().shops.is_empty());
    assert!(s.trade(&rt, &v.id, &id, vec![(trunk.stock[0].key(), 1)], vec![], "").is_err());
    v.visible = false;
    rt.block_on(gm.save_party_vehicle(&v)).unwrap();
    s.sync_now(&rt);
    assert!(s.lock().status.as_ref().unwrap().vehicles.is_empty());
    // the party's junk is specific, for the player as well, by name and count
    let steel = fallout_core::junk::Material::named("Steel").unwrap();
    rt.block_on(gm.set_specific_junk(&party.id, true)).unwrap();
    rt.block_on(gm.add_material(&id, steel, 3)).unwrap();
    s.sync_now(&rt);
    let theirs = rt.block_on(pc.load_character(&id)).unwrap();
    assert!(theirs.specific_junk);
    assert_eq!(theirs.materials.get(&steel), Some(&3));
    // and what the player changes comes back
    rt.block_on(pc.add_material(&id, steel, -1)).unwrap();
    s.sync_now(&rt);
    assert_eq!(rt.block_on(gm.load_character(&id)).unwrap().materials.get(&steel), Some(&2));
    rt.block_on(gm.set_specific_junk(&party.id, false)).unwrap();
    s.sync_now(&rt);
    assert!(!rt.block_on(pc.load_character(&id)).unwrap().specific_junk);
    let key = store.stock[0].key();
    let want = |n: u32| vec![(key.clone(), n)];
    assert!(s.trade(&rt, &store.id, &id, want(1), vec![], "").is_err());
    store.visible = true;
    store.rev = rt.block_on(gm.save_store(&store)).unwrap();
    s.sync_now(&rt);
    let shop = s.lock().status.as_ref().unwrap().shops[0].clone();
    assert_eq!((shop.lines[0].name.as_str(), shop.lines[0].price, shop.free), ("Stimpak", stimpak.cost, false));
    let stims = |db: &Db| {
        let r = rt.block_on(db.load_character(&id)).unwrap();
        (r.caps, r.consumables.iter().filter(|(c, _)| *c == stimpak.id).map(|(_, n)| *n).sum::<u32>())
    };
    let start = stims(&gm);
    assert!(s.trade(&rt, &store.id, &id, want(6), vec![], "").is_err());
    assert_eq!(s.trade(&rt, &store.id, &id, want(1), vec![], "").unwrap().state, "pending");
    // asking again replaces it
    s.trade(&rt, &store.id, &id, want(2), vec![], "for the road").unwrap();
    let asked = host.pending_trades();
    assert_eq!((asked.len(), asked[0].note.as_str(), asked[0].summary.as_str()), (1, "for the road", "buy Stimpak x2"));
    assert_eq!(stims(&gm), start);
    // the GM settles on another price
    let deal = Deal { store_id: store.id.clone(), character_id: id.clone(), buy: asked[0].buy.clone(), sell: vec![], caps: 80 };
    host.approve_trade(&rt, asked[0].id, &deal, &goods, "a friend's price").unwrap();
    assert!(host.approve_trade(&rt, asked[0].id, &deal, &goods, "").is_err());
    s.sync_now(&rt);
    assert_eq!(stims(&gm), (start.0 - 80, start.1 + 2));
    assert_eq!(stims(&pc), stims(&gm));
    assert!(s.lock().messages.iter().any(|m| m.contains("80 caps paid") && m.contains("a friend's price")));
    // declined, and taken back
    let t = s.trade(&rt, &store.id, &id, want(1), vec![], "").unwrap();
    host.decline_trade(t.id, "closed");
    s.sync_now(&rt);
    assert!(s.lock().messages.iter().any(|m| m.contains("declined") && m.contains("closed")));
    let t = s.trade(&rt, &store.id, &id, want(1), vec![], "").unwrap();
    s.cancel_trade(&rt, t.id).unwrap();
    assert!(host.pending_trades().is_empty());
    // a store with free buying: through at once, but selling still waits
    let mut store = rt.block_on(gm.store(&store.id)).unwrap();
    assert_eq!((store.caps, store.stock[0].quantity), (180, 3));
    store.free = true;
    rt.block_on(gm.save_store(&store)).unwrap();
    let before = stims(&gm);
    let t = s.trade(&rt, &store.id, &id, want(1), vec![], "").unwrap();
    assert_eq!(t.state, "approved");
    assert_eq!(stims(&pc), (before.0 - t.caps, before.1 + 1));
    let mine = fallout_core::trade::sellables(&rt.block_on(pc.load_character(&id)).unwrap(), &goods);
    let stim = mine.iter().find(|x| x.kind == "consumables" && x.item == Some(stimpak.id)).unwrap().key();
    assert_eq!(s.trade(&rt, &store.id, &id, vec![], vec![(stim, 1)], "").unwrap().state, "pending");

    // the GM stops hosting: the player's session ends, copies stay
    host.set_hosted(&party.id, &party.name, false);
    s.sync_now(&rt);
    assert!(s.lock().ended);
    assert!(rt.block_on(pc.load_character(&id)).is_ok());
    host.stop();
}
