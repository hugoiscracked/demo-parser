#![macro_use]
use tf_demo_parser::demo::data::DemoTick;
use tf_demo_parser::demo::header::Header;
use tf_demo_parser::demo::parser::analyser::UserInfo;
use tf_demo_parser::demo::parser::gamestateanalyser::{GameStateAnalyser};
use tf_demo_parser::demo::parser::gamestateanalyser::{
    Building, Class, Dispenser, GameState, Kill, PlayerState as PlayerAliveState, Sentry, Team,
    Teleporter, World,
};
use tf_demo_parser::demo::vector::Vector;
use tf_demo_parser::{Demo, DemoParser, ParseError};
use std::error::Error;
use std::fs;
use std::env;
use std::io::Write;
use std::time::SystemTime;

use std::fs::File;
use std::io::prelude::*;
use std::path::Path;


#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Angle(u8);

impl From<f32> for Angle {
    fn from(val: f32) -> Self {
        let ratio = val.rem_euclid(360.0) / 360.0;
        Angle((ratio * u8::max_value() as f32) as u8)
    }
}

impl From<Angle> for f32 {
    fn from(val: Angle) -> Self {
        let ratio = val.0 as f32 / u8::max_value() as f32;
        ratio * 360.0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct XY {
    pub x: f32,
    pub y: f32,
}

impl From<Vector> for XY {
    fn from(vec: Vector) -> Self {
        XY { x: vec.x, y: vec.y }
    }
}


#[derive(Debug, Clone, Copy)]
pub struct WorldBoundaries {
    pub boundary_min: XY,
    pub boundary_max: XY,
}

impl From<World> for WorldBoundaries {
    fn from(world: World) -> Self {
        WorldBoundaries {
            boundary_min: world.boundary_min.into(),
            boundary_max: world.boundary_max.into(),
        }
    }
}

#[derive(Debug)]
pub struct ParsedDemo {
    last_tick: DemoTick,
    pub tick: usize,
    pub players: Vec<Vec<u8>>,
    pub buildings: Vec<Vec<u8>>,
    pub kills: Vec<Kill>,
    pub header: Header,
    pub player_info: Vec<UserInfo>,
    pub max_building_count: usize,
}

impl ParsedDemo {
    pub fn new(header: Header) -> Self {
        ParsedDemo {
            last_tick: DemoTick::default(),
            tick: 0,
            players: Vec::new(),
            buildings: Vec::new(),
            kills: Vec::new(),
            player_info: Vec::new(),
            max_building_count: 0,
            header,
        }
    }

    pub fn push_state(&mut self, game_state: &GameState) {
        if let Some(world) = game_state.world.as_ref() {
            for _tick in u32::from(self.last_tick)..u32::from(game_state.tick) {
                for (index, player) in game_state.players.iter().enumerate() {
                    let state = PlayerState {
                        position: player.position.into(),
                        angle: Angle::from(player.view_angle),
                        health: if player.state == PlayerAliveState::Alive {
                            player.health
                        } else {
                            0
                        },
                        team: player.team,
                        class: player.class,
                        charge: player.charge,
                    };

                    if let None = self.players.get(index) {
                        let mut new_player = Vec::with_capacity(
                            self.header.ticks as usize * PlayerState::PACKET_SIZE,
                        );
                        // backfill with defaults
                        new_player.resize(self.tick * PlayerState::PACKET_SIZE, 0);
                        self.players.push(new_player);
                    };

                    match (self.player_info.get(index), player.info.as_ref()) {
                        (None, Some(info)) => self.player_info.push(info.clone()),
                        _ => {}
                    }

                    let parsed_player = &mut self.players[index];
                    parsed_player.extend_from_slice(&state.pack(world));
                }

                self.max_building_count = self.max_building_count.max(game_state.buildings.len());
                for (index, building) in game_state.buildings.values().enumerate() {
                    let state = BuildingState::new(building);

                    if let None = self.buildings.get(index) {
                        let new_building = Vec::with_capacity(
                            self.header.ticks as usize * BuildingState::PACKET_SIZE,
                        );
                        self.buildings.push(new_building);
                    };

                    let parsed_building = &mut self.buildings[index];
                    parsed_building.resize(self.tick * BuildingState::PACKET_SIZE, 0);

                    parsed_building.extend_from_slice(&state.pack(world));
                }
                self.tick += 1;
            }
            self.last_tick = game_state.tick;
        }
    }

    pub fn finish(&mut self) {
        for parsed_building in self.buildings.iter_mut() {
            parsed_building.resize(self.tick * BuildingState::PACKET_SIZE, 0);
        }
    }

    pub fn size(&self) -> usize {
        self.players
            .iter()
            .fold(0, |size, player| size + player.len())
    }
}



#[derive(Debug, Default, Clone, PartialEq)]
pub struct PlayerState {
    pub position: Vector,
    pub angle: Angle,
    pub health: u16,
    pub team: Team,
    pub class: Class,
    pub charge: u8,
}

impl PlayerState {
    const PACKET_SIZE: usize = 8;

    pub fn pack(&self, world: &World) -> [u8; Self::PACKET_SIZE] {
        // for the purpose of viewing the demo in the browser we dont really need high accuracy for
        // position or angle, so we save a bunch of space by truncating those down to half the number
        // of bits
        fn pack_f32(val: f32, min: f32, max: f32) -> u16 {
            let ratio = (val - min) / (max - min);
            (ratio * u16::max_value() as f32) as u16
        }

        let x = pack_f32(self.position.x, world.boundary_min.x, world.boundary_max.x).to_le_bytes();
        let y = pack_f32(self.position.y, world.boundary_min.y, world.boundary_max.y).to_le_bytes();
        // 2 bits for team
        // 4 bits for class
        // 10 bits for health
        let team_class_health =
            ((self.team as u16) << 14) + ((self.class as u16) << 10) + self.health;
        let combined_bytes = team_class_health.to_le_bytes();

        [
            x[0],
            x[1],
            y[0],
            y[1],
            combined_bytes[0],
            combined_bytes[1],
            self.angle.0,
            self.charge,
        ]
    }

    #[allow(dead_code)]
    pub fn unpack(bytes: [u8; 8], world: &World) -> Self {
        fn unpack_f32(val: u16, min: f32, max: f32) -> f32 {
            let ratio = val as f32 / (u16::max_value() as f32);
            ratio * (max - min) + min
        }

        let x = unpack_f32(
            u16::from_le_bytes([bytes[0], bytes[1]]),
            world.boundary_min.x,
            world.boundary_max.x,
        );
        let y = unpack_f32(
            u16::from_le_bytes([bytes[2], bytes[3]]),
            world.boundary_min.y,
            world.boundary_max.y,
        );
        let z = unpack_f32(
            u16::from_le_bytes([bytes[4], bytes[5]]),
            world.boundary_min.y,
            world.boundary_max.y,
        );
        let team_class_health = u16::from_le_bytes([bytes[4], bytes[5]]);
        let health = team_class_health & 1023;
        let angle = Angle(bytes[6]);
        let team = Team::new(team_class_health >> 14);
        let class = Class::new((team_class_health >> 10) & 15);
        let charge = bytes[7];

        PlayerState {
            position: Vector { x, y, z },
            angle,
            health,
            team,
            class,
            charge,
        }
    }
}


#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum BuildingType {
    TeleporterEntrance = 0,
    TeleporterExit = 1,
    Dispenser = 2,
    Level1Sentry = 3,
    Level2Sentry = 4,
    Level3Sentry = 5,
    MiniSentry = 6,
    Unknown = 7,
}

impl Default for BuildingType {
    fn default() -> Self {
        BuildingType::Unknown
    }
}

impl BuildingType {
    pub fn new(raw: u8) -> BuildingType {
        match raw {
            0 => Self::TeleporterEntrance,
            1 => Self::TeleporterExit,
            2 => Self::Dispenser,
            3 => Self::Level1Sentry,
            4 => Self::Level2Sentry,
            5 => Self::Level3Sentry,
            6 => Self::MiniSentry,
            _ => Self::Unknown,
        }
    }

    pub fn from_building(building: &Building) -> Self {
        match building {
            Building::Sentry(Sentry { is_mini: true, .. }) => BuildingType::MiniSentry,
            Building::Sentry(Sentry {
                is_mini: false,
                level: 1,
                ..
            }) => BuildingType::Level1Sentry,
            Building::Sentry(Sentry {
                is_mini: false,
                level: 2,
                ..
            }) => BuildingType::Level2Sentry,
            Building::Sentry(Sentry {
                is_mini: false,
                level: 3,
                ..
            }) => BuildingType::Level3Sentry,
            Building::Dispenser(Dispenser { .. }) => BuildingType::Dispenser,
            Building::Teleporter(Teleporter {
                is_entrance: true, ..
            }) => BuildingType::TeleporterEntrance,
            Building::Teleporter(Teleporter {
                is_entrance: false, ..
            }) => BuildingType::TeleporterExit,
            _ => BuildingType::Unknown,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct BuildingState {
    position: Vector,
    angle: Angle,
    health: u16,
    team: Team,
    ty: BuildingType,
    level: u8,
}

impl BuildingState {
    const PACKET_SIZE: usize = 7;

    pub fn new(building: &Building) -> Self {
        let position = building.position();
        BuildingState {
            position: Vector {
                x: position.x,
                y: position.y,
                z: position.z,
            },
            angle: Angle::from(building.angle()),
            health: building.health(),
            team: building.team(),
            ty: BuildingType::from_building(building),
            level: building.level(),
        }
    }

    pub fn pack(&self, world: &World) -> [u8; 7] {
        // for the purpose of viewing the demo in the browser we dont really need high accuracy for
        // position or angle, so we save a bunch of space by truncating those down to half the number
        // of bits
        fn pack_f32(val: f32, min: f32, max: f32) -> u16 {
            let ratio = (val - min) / (max - min);
            (ratio * u16::max_value() as f32) as u16
        }

        let x = pack_f32(self.position.x, world.boundary_min.x, world.boundary_max.x).to_le_bytes();
        let y = pack_f32(self.position.y, world.boundary_min.y, world.boundary_max.y).to_le_bytes();
        // 2 bits level
        // 1 bit team
        // 3 bits for type
        // 10 bits for health
        let team = if self.team == Team::Blue { 0 } else { 1 };
        let team_type_health = ((self.level as u16) << 14)
            + ((team as u16) << 13)
            + ((self.ty as u16) << 10)
            + self.health;
        let combined_bytes = team_type_health.to_le_bytes();

        [
            x[0],
            x[1],
            y[0],
            y[1],
            combined_bytes[0],
            combined_bytes[1],
            self.angle.0,
        ]
    }
}


pub struct FlatState {
    pub player_count: usize,
    pub building_count: usize,
    pub boundaries: WorldBoundaries,
    pub interval_per_tick: f32,
    pub tick_count: u32,
    kill_ticks: Box<[u32]>,
    attackers: Box<[u8]>,
    assisters: Box<[u8]>,
    victims: Box<[u8]>,
    weapons: Vec<String>,
    player_info: Vec<UserInfo>,
    data: Box<[u8]>,
    header: Header,
}

impl FlatState {
    pub fn new(parsed: ParsedDemo, world: World) -> Self {
        let ParsedDemo {
            players,
            header,
            buildings,
            max_building_count,
            tick,
            ..
        } = parsed;

        let player_count = players.len();
        let building_count = max_building_count;

        let flat: Vec<_> = players
            .into_iter()
            .chain(buildings.into_iter())
            .flat_map(|data| data.into_iter())
            .collect();

        FlatState {
            player_count,
            building_count,
            tick_count: tick as u32,
            boundaries: world.into(),
            interval_per_tick: header.duration / (header.ticks as f32),
            data: flat.into_boxed_slice(),
            kill_ticks: parsed.kills.iter().map(|kill| kill.tick.into()).collect(),
            attackers: parsed
                .kills
                .iter()
                .map(|kill| kill.attacker_id as u8)
                .collect(),
            assisters: parsed
                .kills
                .iter()
                .map(|kill| kill.assister_id as u8)
                .collect(),
            victims: parsed
                .kills
                .iter()
                .map(|kill| kill.victim_id as u8)
                .collect(),
            weapons: parsed.kills.into_iter().map(|kill| kill.weapon).collect(),
            player_info: parsed.player_info,
            header,
        }
    }
}


pub fn get_data(state: FlatState) -> Box<[u8]> {
    state.data
}
pub fn get_map(state: &FlatState) -> String {
    state.header.map.clone()
}
pub fn get_kill_ticks(state: &FlatState) -> Box<[u32]> {
    state.kill_ticks.clone()
}
pub fn get_attacker_ids(state: &FlatState) -> Box<[u8]> {
    state.attackers.clone()
}
pub fn get_assister_ids(state: &FlatState) -> Box<[u8]> {
    state.assisters.clone()
}
pub fn get_victim_ids(state: &FlatState) -> Box<[u8]> {
    state.victims.clone()
}
pub fn get_weapon(state: &FlatState, kill_id: usize) -> String {
    state.weapons[kill_id].clone()
}
pub fn get_player_name(state: &FlatState, player_id: usize) -> String {
    state.player_info[player_id].name.clone()
}
pub fn get_player_entity_id(state: &FlatState, player_id: usize) -> u32 {
    state.player_info[player_id].entity_id.into()
}
pub fn get_player_user_id(state: &FlatState, player_id: usize) -> u16 {
    state.player_info[player_id].user_id.into()
}
pub fn get_player_steam_id(state: &FlatState, player_id: usize) -> String {
    state.player_info[player_id].steam_id.clone()
}



pub fn parse_demo_inner(
    buffer: &[u8],
) -> Result<(ParsedDemo, Option<World>), ParseError> {
    let demo = Demo::new(buffer);

    let parser = DemoParser::new_with_analyser(demo.get_stream(), GameStateAnalyser::default());
    let (header, mut ticker) = parser.ticker()?;

    let total_ticks = header.ticks;
    let mut last_progress = 0.0;

    let mut parsed_demo = ParsedDemo::new(header);


    while ticker.tick()? {
        parsed_demo.push_state(ticker.state());
        let new_progress =
            ((u32::from(ticker.state().tick) as f32 / total_ticks as f32) * 100.0).floor();
        if new_progress > last_progress {
            last_progress = new_progress;
        }
    }

    parsed_demo.finish();

    let state = ticker.into_state();

    parsed_demo.kills = state.kills;
    Ok((parsed_demo, state.world))
}
// Other existing code...

fn main() -> Result<(), Box<dyn Error>> {
    let start = SystemTime::now();
    let args: Vec<String> = env::args().collect();

    if args.len() < 1 {
        eprintln!("Usage: {} <demo_filename>", args[0]);
        return Err("Missing demo filename argument".into());
    }
    let file = fs::read(&args[1])?;

    // println!("{:?}",file);

    let file_name_vec = &args[1].split('/').collect::<Vec<&str>>();
    let binding = file_name_vec[file_name_vec.len()-1].to_string();
    let file_name = binding.split('.').collect::<Vec<&str>>()[0];    


    // if !Path::new("./output").exists() {
    //     fs::create_dir("./output")?;
    // } 

    //let output_file_path = "output/".to_owned()+"demo_parsed.json";
    let output_file_path = "./parsed_demos/".to_owned()+file_name+".json";
    let mut output_file = File::create(output_file_path.clone())?;


    let demo = Demo::new(&file);

    let parser = DemoParser::new_with_analyser(demo.get_stream(), GameStateAnalyser::default());
    let (header, mut ticker) = parser.ticker()?;
    let total_ticks = header.ticks;
    let mut last_progress = 0.0;

    let mut parsed_demo = ParsedDemo::new(header);

    let parser = DemoParser::new(demo.get_stream());
    let (header2, rounds_state) = parser.parse()?;

    println!("{:?}",header2);

    //let mut json_output = vec![];
    //let mut player_info = vec![];
    //let mut kills = vec![];
    //let mut rounds = vec![];
    //let mut map = format!("{}"," ");


    let mut iterator = 0;
    let mut time = vec![];
    let mut players = vec![];

    let mut team_red_health = vec![];
    let mut team_blu_health = vec![];
    let mut team_red_avg_angle = vec![];
    let mut team_blu_avg_angle = vec![];
    
    let mut team_blu_avg_pos_x = vec![];
    let mut team_blu_avg_pos_y = vec![];
    let mut team_blu_avg_pos_z = vec![];
    
    let mut team_red_avg_pos_x = vec![];
    let mut team_red_avg_pos_y = vec![];
    let mut team_red_avg_pos_z = vec![];
    

    let mut rounds = vec![];
    //let mut rounds_win = vec![];
    let mut counter_3sec = 0;
    
    
    // let (parsed_demo_, world_opt) = parse_demo_inner(&file)?;
    // let world = world_opt.unwrap();
    // let flat_state = FlatState::new(parsed_demo_, world);


    // for i in 0..flat_state.player_count {
    for i in 0..13 {
        if i != 0 {
            players.push(vec![]);
            players.push(vec![]);
            players.push(vec![]);
            players.push(vec![]);
        }
    }

    let loading = "parsing : ";
    print!("{}",loading);
    std::io::stdout().flush().unwrap();

    let mut temp_round_tick = 0;
    while ticker.tick()? {
        if counter_3sec%11 == 0 {
            parsed_demo.push_state(ticker.state());
            let new_progress = ((u32::from(ticker.state().tick) as f32 / total_ticks as f32) * 100.0).floor();
            if new_progress > last_progress {
                last_progress = new_progress;
                print!("\r{}{}%", loading, new_progress);
                std::io::stdout().flush().unwrap();
            }

            let game_state = ticker.state();
            let curr_tick = u32::from(game_state.tick);

            let mut index_ = 0;
            
            for round in &rounds_state.rounds {
                let round_end_tick = round.end_tick.into();
                
                if curr_tick <= round_end_tick && curr_tick > temp_round_tick {
                    rounds.push(format!("\"{}\":{:?}", iterator, index_));

                    if curr_tick >= round_end_tick {
                        temp_round_tick = round_end_tick;
                    }
                    //println!("{:?}; {:?}; {:?}\t => {:?}\n", curr_tick, temp_round_tick, round_end_tick, index);
                    break;
                }
                index_ += 1;
            }
            
            if index_ == rounds_state.rounds.len() {
                rounds.push(format!("\"{}\":{:?}", iterator, index_));
            }
            

            let mut red_health = 0.0;
            let mut blu_health = 0.0;
            let mut red_avg_angle = 0.0;
            let mut blu_avg_angle = 0.0;

            let mut red_avg_pos_x = 0.0;
            let mut red_avg_pos_y = 0.0;
            let mut red_avg_pos_z = 0.0;
            let mut blu_avg_pos_x = 0.0;
            let mut blu_avg_pos_y = 0.0;
            let mut blu_avg_pos_z = 0.0;
            
            let mut nb_players_red = 0.0;
            let mut nb_players_blu = 0.0;

            
            let mut sorted_players = vec![];
            let mut buff_players = vec![];
            for (i, player) in game_state.players.iter().enumerate() {
                if i != 0 {
                    if player.team == Team::Blue { buff_players.push(player) }
                    else { sorted_players.push(player) }
                }
            }
            for player in buff_players {
                sorted_players.push(player)
            }
            
            let mut i = 0;
            for player in sorted_players {
                players[4*i].push(format!("\"{}\":{}", iterator, player.position.x));
                players[4*i+1].push(format!("\"{}\":{}", iterator, player.position.y));
                players[4*i+2].push(format!("\"{}\":{}", iterator, player.position.z));
                players[4*i+3].push(format!("\"{}\":{}", iterator, player.health));

                if player.team == Team::Blue {
                    red_health += f32::from(player.health);
                    red_avg_angle += player.view_angle;
                    red_avg_pos_x += player.position.x;
                    red_avg_pos_y += player.position.y;
                    red_avg_pos_z += player.position.z;
                    nb_players_red += 1.0;
                }
                else if player.team == Team::Red {
                    blu_health += f32::from(player.health);
                    blu_avg_angle += player.view_angle;
                    blu_avg_pos_x += player.position.x;
                    blu_avg_pos_y += player.position.y;
                    blu_avg_pos_z += player.position.z;
                    nb_players_blu += 1.0;
                }
                i += 1;
            }
            
            if iterator != 0 {
                team_red_health.push(format!("\"{}\":{}", iterator, red_health / nb_players_red));
                team_blu_health.push(format!("\"{}\":{}", iterator, blu_health / nb_players_blu));
                team_red_avg_angle.push(format!("\"{}\":{}", iterator, red_avg_angle / nb_players_red));
                team_blu_avg_angle.push(format!("\"{}\":{}", iterator, blu_avg_angle / nb_players_blu));

                team_red_avg_pos_x.push(format!("\"{}\":{}", iterator, red_avg_pos_x / nb_players_red));
                team_red_avg_pos_y.push(format!("\"{}\":{}", iterator, red_avg_pos_y / nb_players_red));
                team_red_avg_pos_z.push(format!("\"{}\":{}", iterator, red_avg_pos_z / nb_players_red));

                team_blu_avg_pos_x.push(format!("\"{}\":{}", iterator, blu_avg_pos_x / nb_players_blu));
                team_blu_avg_pos_y.push(format!("\"{}\":{}", iterator, blu_avg_pos_y / nb_players_blu));
                team_blu_avg_pos_z.push(format!("\"{}\":{}", iterator, blu_avg_pos_z / nb_players_blu));
            }
            else {
                team_red_health.push(format!("\"{}\":{}", iterator, 0));
                team_blu_health.push(format!("\"{}\":{}", iterator, 0));
                team_red_avg_angle.push(format!("\"{}\":{}", iterator, 0));
                team_blu_avg_angle.push(format!("\"{}\":{}", iterator, 0));

                team_red_avg_pos_x.push(format!("\"{}\":{}", iterator, 0));
                team_red_avg_pos_y.push(format!("\"{}\":{}", iterator, 0));
                team_red_avg_pos_z.push(format!("\"{}\":{}", iterator, 0));

                team_blu_avg_pos_x.push(format!("\"{}\":{}", iterator, 0));
                team_blu_avg_pos_y.push(format!("\"{}\":{}", iterator, 0));
                team_blu_avg_pos_z.push(format!("\"{}\":{}", iterator, 0));
            }

            time.push(format!("\"{}\":{}", iterator, iterator));
            iterator = iterator+1;
        }
        counter_3sec = u32::from(ticker.state().tick)%200;
    }

    
    let mut players_position = vec![];
    let mut temp_index = 0;
    for value in players{
        let dir;
        match temp_index%4{
            0=>dir = "x",
            1=>dir = "y",
            2=>dir = "z",
            3=>dir = "health",
            _=>dir = "x",
        }

        players_position.push(format!(
            "\n\t\"Player{}_{}\": {{ {}  }}",
            temp_index/4,
            dir,
            value.join(", ")
        ));
        temp_index += 1;
    }


    let mut average_team_pos = vec![];
    average_team_pos.push(format!(
        "\n\t\"TeamRedAveragePosX\": {{ {} }},\n\n\t\"TeamRedAveragePosY\": {{ {} }},\n\n\t\"TeamRedAveragePosZ\": {{ {} }},\n\n\t\"TeamBlueAveragePosX\": {{ {} }},\n\n\t\"TeamBlueAveragePosY\": {{ {} }},\n\n\t\"TeamBlueAveragePosZ\": {{ {} }}",
        team_red_avg_pos_x.join(", "),
        team_red_avg_pos_y.join(", "),
        team_red_avg_pos_z.join(", "),
        team_blu_avg_pos_x.join(", "),
        team_blu_avg_pos_y.join(", "),
        team_blu_avg_pos_z.join(", ")
    ));


    let mut team_data = vec![];
    team_data.push(format!(
        "\n\t\"TeamRedHealth\": {{ {} }},\n\n\t\"TeamBlueHealth\": {{ {} }},\n\n\t\"TeamRedAverageAngle\": {{ {} }},\n\n\t\"TeamBlueAverageAngle\": {{ {} }},\n\n\t{}",
        team_red_health.join(", "),
        team_blu_health.join(", "),
        team_red_avg_angle.join(", "),
        team_blu_avg_angle.join(", "),
        average_team_pos.join(",\n")
    ));


    /*
    json_output_data = format!(
        "{{ \n\t\"Tick\": {{ {} }},\n\n\t\"Player\": {{ {} }},\n\n\t\"posX\": {{ {} }},\n\n\t\"posY\": {{ {} }},\n\n\t\"posZ\": {{ {} }},\n\n\t\"Round\": {{ {} }},\n\n\t\"Round_win\": {{ {} }}\n}}", 
        time.join(", "), 
        players.join(", "),
        pos_x.join(", "),
        pos_y.join(", "),
        pos_z.join(", "),
        rounds.join(", "), 
        rounds_win.join(", "),
    );
    */
    
    
    let json_output_data = format!(
        "{{ \n\t\"Tick\": {{ \n{} \n }},\n\n\t\"Round\": {{ \n{} \n }},\n\n\t{}\n,\n\n\t{}\n}}", 
        time.join(",\n"), 
        rounds.join(",\n"), 
        players_position.join(",\n"),
        team_data.join(",\n"),
    );


/*
    else {
        while ticker.tick()? {
            parsed_demo.push_state(ticker.state());
            let new_progress =
                ((u32::from(ticker.state().tick) as f32 / total_ticks as f32) * 100.0).floor();
            if new_progress > last_progress {
                last_progress = new_progress;
            }
            
            let game_state = ticker.state();
            let mut players_state = vec![];

            for (index, player) in game_state.players.iter().enumerate() {
                let mut state_ = vec![];
                state_.push(format!(
                        "\"PlayerState\": {{\"position\": {{\"Vector\": {{\"x\":{}, \"y\":{}, \"z\":{}}}}}, \"angle\": {}, \"health\": {}, \"team\": \"{:?}\", \"class\": \"{}\", \"charge\": \"{}\"}}",
                        player.position.x,
                        player.position.y,
                        player.position.z,
                        player.view_angle,
                        if player.state == PlayerAliveState::Alive {
                            player.health
                        } else {
                            0
                        },
                        player.team,
                        player.class,
                        player.charge,
                    ));
                players_state.push(format!("\"Player {}\": {{ {} }}", index, state_.join(",\n")));
            }

            let mut buildings_state = vec![];
            for (index, building) in game_state.buildings.values().enumerate() {
                let buidling = BuildingState::new(building);
                let mut state_ = vec![];
                state_.push(format!(
                        "\"BuildingState\": {{\"position\": {{\"Vector\": {{\"x\":{}, \"y\":{}, \"z\":{}}}}}, \"angle\": {:?}, \"health\": {}, \"team\": \"{:?}\", \"ty\": \"{:?}\", \"level\": \"{}\"}}",
                        buidling.position.x,
                        buidling.position.y,
                        buidling.position.z,
                        building.angle(),
                        buidling.health,
                        buidling.team,
                        buidling.ty,
                        buidling.level,
                    ));
                buildings_state.push(format!("\"Player {}\": {{ {} }}", index, state_.join(",\n")));
            }

            json_output.push(format!(
                "\"Tick {}\": {{\"Player States\": {{ {} }}, \"Building States\": {{ {} }}}}", 
                u32::from(game_state.tick), 
                players_state.join(", "), 
                buildings_state.join(", ")
            ));
        }

        let (parsed_demo_, world_opt) = parse_demo_inner(&file)?;
        let world = world_opt.unwrap();
        let flat_state = FlatState::new(parsed_demo_, world);


        map = format!("\"Map\": \"{}\"", get_map(&flat_state));

        for i in 0..flat_state.player_count {
            player_info.push(format!(
                "\"Player {}\": {{\"Name\": \"{}\", \"Entity ID\": {}, \"Steam ID\": \"{}\", \"User ID\": {}}}",
                i,
                get_player_name(&flat_state, i),
                get_player_entity_id(&flat_state, i),
                get_player_steam_id(&flat_state, i),
                get_player_user_id(&flat_state, i)
            ));
        }

        let kill_ticks = get_kill_ticks(&flat_state);
        let attacker_ids = get_attacker_ids(&flat_state);
        let assister_ids = get_assister_ids(&flat_state);
        let victim_ids = get_victim_ids(&flat_state);

        for i in 0..kill_ticks.len() {
            kills.push(format!(
                "\"Kill {}\": {{\"Tick\": {}, \"Attacker\": {}, \"Assister\": {}, \"Victim\": {}, \"Weapon\": \"{}\"}}",
                i,
                kill_ticks[i],
                attacker_ids[i],
                assister_ids[i],
                victim_ids[i],
                get_weapon(&flat_state, i)
            ));
        }
    }
*/

    parsed_demo.finish();

    write!(output_file, "{}", json_output_data).expect("Failed to write");
    

    /*
    else {
        write!(
            output_file, 
            "{{\n\t{},\n\t\"Player info\": {{\n\t\t{} }},\n\t\"Kills\": {{\n\t\t{} }},\n\t\"Game States\": {{\n\t\t{}}}\n}}",
            map,
            player_info.join(",\n\t\t"),
            kills.join(",\n\t\t"),
            json_output.join(",\n\t\t")
        ).expect("Failed to write");
    }
    */

    let new_sys_time = SystemTime::now();
    println!("\n{:?}.",new_sys_time.duration_since(start));

    Ok(())
}