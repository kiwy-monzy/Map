use serde::{Deserialize, Serialize};

// Country with embedded airports database
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CountryWithAirports {
    pub country: super::Country,
    pub airports: Vec<AirportBrief>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AirportBrief {
    pub id: u32,
    pub name: String,
    pub iata: String,
    pub icao: String,
    pub city: String,
}

/// Get popular airports for a country by country code
pub fn get_popular_airports(country_code: &str) -> Vec<AirportBrief> {
    let code = country_code.to_uppercase();

    match code.as_str() {
        // North America
        "CA" | "CAN" => vec![
            AirportBrief {
                id: 3971,
                name: "Edmonton International Airport".to_string(),
                iata: "YEG".to_string(),
                icao: "CYEG".to_string(),
                city: "Edmonton".to_string(),
            },
            AirportBrief {
                id: 56,
                name: "Toronto Pearson International Airport".to_string(),
                iata: "YYZ".to_string(),
                icao: "CYYZ".to_string(),
                city: "Toronto".to_string(),
            },
            AirportBrief {
                id: 71,
                name: "Vancouver International Airport".to_string(),
                iata: "YVR".to_string(),
                icao: "CYVR".to_string(),
                city: "Vancouver".to_string(),
            },
            AirportBrief {
                id: 54,
                name: "Calgary International Airport".to_string(),
                iata: "YYC".to_string(),
                icao: "CYYC".to_string(),
                city: "Calgary".to_string(),
            },
            AirportBrief {
                id: 57,
                name: "Montréal-Pierre Elliott Trudeau International Airport".to_string(),
                iata: "YUL".to_string(),
                icao: "CYUL".to_string(),
                city: "Montreal".to_string(),
            },
            AirportBrief {
                id: 55,
                name: "Ottawa Macdonald-Cartier International Airport".to_string(),
                iata: "YOW".to_string(),
                icao: "CYOW".to_string(),
                city: "Ottawa".to_string(),
            },
            AirportBrief {
                id: 58,
                name: "Halifax Stanfield International Airport".to_string(),
                iata: "YHZ".to_string(),
                icao: "CYHZ".to_string(),
                city: "Halifax".to_string(),
            },
            AirportBrief {
                id: 60,
                name: "Winnipeg James Armstrong Richardson International Airport".to_string(),
                iata: "YWG".to_string(),
                icao: "CYWG".to_string(),
                city: "Winnipeg".to_string(),
            },
        ],
        "US" | "USA" => vec![
            AirportBrief {
                id: 3550,
                name: "Los Angeles International Airport".to_string(),
                iata: "LAX".to_string(),
                icao: "KLAX".to_string(),
                city: "Los Angeles".to_string(),
            },
            AirportBrief {
                id: 20,
                name: "John F. Kennedy International Airport".to_string(),
                iata: "JFK".to_string(),
                icao: "KJFK".to_string(),
                city: "New York".to_string(),
            },
            AirportBrief {
                id: 100,
                name: "Chicago O'Hare International Airport".to_string(),
                iata: "ORD".to_string(),
                icao: "KORD".to_string(),
                city: "Chicago".to_string(),
            },
            AirportBrief {
                id: 24,
                name: "Hartsfield-Jackson Atlanta International Airport".to_string(),
                iata: "ATL".to_string(),
                icao: "KATL".to_string(),
                city: "Atlanta".to_string(),
            },
            AirportBrief {
                id: 23,
                name: "Dallas/Fort Worth International Airport".to_string(),
                iata: "DFW".to_string(),
                icao: "KDFW".to_string(),
                city: "Dallas".to_string(),
            },
            AirportBrief {
                id: 824,
                name: "Denver International Airport".to_string(),
                iata: "DEN".to_string(),
                icao: "KDEN".to_string(),
                city: "Denver".to_string(),
            },
            AirportBrief {
                id: 21,
                name: "San Francisco International Airport".to_string(),
                iata: "SFO".to_string(),
                icao: "KSFO".to_string(),
                city: "San Francisco".to_string(),
            },
            AirportBrief {
                id: 26,
                name: "Seattle-Tacoma International Airport".to_string(),
                iata: "SEA".to_string(),
                icao: "KSEA".to_string(),
                city: "Seattle".to_string(),
            },
            AirportBrief {
                id: 22,
                name: "Miami International Airport".to_string(),
                iata: "MIA".to_string(),
                icao: "KMIA".to_string(),
                city: "Miami".to_string(),
            },
            AirportBrief {
                id: 25,
                name: "Boston Logan International Airport".to_string(),
                iata: "BOS".to_string(),
                icao: "KBOS".to_string(),
                city: "Boston".to_string(),
            },
        ],
        // Europe
        "GB" | "GBR" => vec![
            AirportBrief {
                id: 65,
                name: "London Heathrow Airport".to_string(),
                iata: "LHR".to_string(),
                icao: "EGLL".to_string(),
                city: "London".to_string(),
            },
            AirportBrief {
                id: 66,
                name: "London Gatwick Airport".to_string(),
                iata: "LGW".to_string(),
                icao: "EGKK".to_string(),
                city: "London".to_string(),
            },
            AirportBrief {
                id: 67,
                name: "Manchester Airport".to_string(),
                iata: "MAN".to_string(),
                icao: "EGCC".to_string(),
                city: "Manchester".to_string(),
            },
            AirportBrief {
                id: 68,
                name: "London Stansted Airport".to_string(),
                iata: "STN".to_string(),
                icao: "EGSS".to_string(),
                city: "London".to_string(),
            },
            AirportBrief {
                id: 69,
                name: "Birmingham Airport".to_string(),
                iata: "BHX".to_string(),
                icao: "EGBB".to_string(),
                city: "Birmingham".to_string(),
            },
            AirportBrief {
                id: 70,
                name: "Edinburgh Airport".to_string(),
                iata: "EDI".to_string(),
                icao: "EGPH".to_string(),
                city: "Edinburgh".to_string(),
            },
        ],
        "DE" | "DEU" => vec![
            AirportBrief {
                id: 136,
                name: "Frankfurt Airport".to_string(),
                iata: "FRA".to_string(),
                icao: "EDDF".to_string(),
                city: "Frankfurt".to_string(),
            },
            AirportBrief {
                id: 137,
                name: "Munich Airport".to_string(),
                iata: "MUC".to_string(),
                icao: "EDDM".to_string(),
                city: "Munich".to_string(),
            },
            AirportBrief {
                id: 138,
                name: "Berlin Brandenburg Airport".to_string(),
                iata: "BER".to_string(),
                icao: "EDDB".to_string(),
                city: "Berlin".to_string(),
            },
            AirportBrief {
                id: 139,
                name: "Düsseldorf Airport".to_string(),
                iata: "DUS".to_string(),
                icao: "EDDL".to_string(),
                city: "Düsseldorf".to_string(),
            },
            AirportBrief {
                id: 140,
                name: "Hamburg Airport".to_string(),
                iata: "HAM".to_string(),
                icao: "EDDH".to_string(),
                city: "Hamburg".to_string(),
            },
        ],
        "FR" | "FRA" => vec![
            AirportBrief {
                id: 123,
                name: "Paris Charles de Gaulle Airport".to_string(),
                iata: "CDG".to_string(),
                icao: "LFPG".to_string(),
                city: "Paris".to_string(),
            },
            AirportBrief {
                id: 124,
                name: "Paris Orly Airport".to_string(),
                iata: "ORY".to_string(),
                icao: "LFPO".to_string(),
                city: "Paris".to_string(),
            },
            AirportBrief {
                id: 125,
                name: "Nice Côte d'Azur Airport".to_string(),
                iata: "NCE".to_string(),
                icao: "LFMN".to_string(),
                city: "Nice".to_string(),
            },
            AirportBrief {
                id: 126,
                name: "Lyon-Saint Exupéry Airport".to_string(),
                iata: "LYS".to_string(),
                icao: "LFLL".to_string(),
                city: "Lyon".to_string(),
            },
        ],
        "ES" | "ESP" => vec![
            AirportBrief {
                id: 156,
                name: "Madrid Barajas Airport".to_string(),
                iata: "MAD".to_string(),
                icao: "LEMD".to_string(),
                city: "Madrid".to_string(),
            },
            AirportBrief {
                id: 157,
                name: "Barcelona El Prat Airport".to_string(),
                iata: "BCN".to_string(),
                icao: "LEBL".to_string(),
                city: "Barcelona".to_string(),
            },
            AirportBrief {
                id: 158,
                name: "Málaga Airport".to_string(),
                iata: "AGP".to_string(),
                icao: "LEMG".to_string(),
                city: "Málaga".to_string(),
            },
        ],
        "IT" | "ITA" => vec![
            AirportBrief {
                id: 147,
                name: "Rome Fiumicino Airport".to_string(),
                iata: "FCO".to_string(),
                icao: "LIRF".to_string(),
                city: "Rome".to_string(),
            },
            AirportBrief {
                id: 148,
                name: "Milan Malpensa Airport".to_string(),
                iata: "MXP".to_string(),
                icao: "LIMC".to_string(),
                city: "Milan".to_string(),
            },
            AirportBrief {
                id: 149,
                name: "Venice Marco Polo Airport".to_string(),
                iata: "VCE".to_string(),
                icao: "LIPZ".to_string(),
                city: "Venice".to_string(),
            },
        ],
        "NL" | "NLD" => vec![
            AirportBrief {
                id: 141,
                name: "Amsterdam Schiphol Airport".to_string(),
                iata: "AMS".to_string(),
                icao: "EHAM".to_string(),
                city: "Amsterdam".to_string(),
            },
            AirportBrief {
                id: 142,
                name: "Rotterdam The Hague Airport".to_string(),
                iata: "RTM".to_string(),
                icao: "EHRD".to_string(),
                city: "Rotterdam".to_string(),
            },
        ],
        // Asia
        "JP" | "JPN" => vec![
            AirportBrief {
                id: 229,
                name: "Tokyo Haneda Airport".to_string(),
                iata: "HND".to_string(),
                icao: "RJTT".to_string(),
                city: "Tokyo".to_string(),
            },
            AirportBrief {
                id: 230,
                name: "Tokyo Narita International Airport".to_string(),
                iata: "NRT".to_string(),
                icao: "RJAA".to_string(),
                city: "Tokyo".to_string(),
            },
            AirportBrief {
                id: 231,
                name: "Osaka Kansai International Airport".to_string(),
                iata: "KIX".to_string(),
                icao: "RJBB".to_string(),
                city: "Osaka".to_string(),
            },
        ],
        "CN" | "CHN" => vec![
            AirportBrief {
                id: 217,
                name: "Beijing Capital International Airport".to_string(),
                iata: "PEK".to_string(),
                icao: "ZBAA".to_string(),
                city: "Beijing".to_string(),
            },
            AirportBrief {
                id: 218,
                name: "Shanghai Pudong International Airport".to_string(),
                iata: "PVG".to_string(),
                icao: "ZSPD".to_string(),
                city: "Shanghai".to_string(),
            },
            AirportBrief {
                id: 219,
                name: "Guangzhou Baiyun International Airport".to_string(),
                iata: "CAN".to_string(),
                icao: "ZGGG".to_string(),
                city: "Guangzhou".to_string(),
            },
            AirportBrief {
                id: 220,
                name: "Shenzhen Bao'an International Airport".to_string(),
                iata: "SZX".to_string(),
                icao: "ZGSZ".to_string(),
                city: "Shenzhen".to_string(),
            },
        ],
        "IN" | "IND" => vec![
            AirportBrief {
                id: 247,
                name: "Indira Gandhi International Airport".to_string(),
                iata: "DEL".to_string(),
                icao: "VIDP".to_string(),
                city: "Delhi".to_string(),
            },
            AirportBrief {
                id: 248,
                name: "Chhatrapati Shivaji Maharaj International Airport".to_string(),
                iata: "BOM".to_string(),
                icao: "VABB".to_string(),
                city: "Mumbai".to_string(),
            },
            AirportBrief {
                id: 249,
                name: "Kempegowda International Airport".to_string(),
                iata: "BLR".to_string(),
                icao: "VOBL".to_string(),
                city: "Bangalore".to_string(),
            },
        ],
        // Africa
        "TZ" | "TZA" => vec![
            AirportBrief {
                id: 1190,
                name: "Julius Nyerere International Airport".to_string(),
                iata: "DAR".to_string(),
                icao: "HTDA".to_string(),
                city: "Dar es Salaam".to_string(),
            },
            AirportBrief {
                id: 1191,
                name: "Kilimanjaro International Airport".to_string(),
                iata: "JRO".to_string(),
                icao: "HTKJ".to_string(),
                city: "Kilimanjaro".to_string(),
            },
            AirportBrief {
                id: 1192,
                name: "Abeid Amani Karume International Airport".to_string(),
                iata: "ZNZ".to_string(),
                icao: "HTZA".to_string(),
                city: "Zanzibar".to_string(),
            },
            AirportBrief {
                id: 1193,
                name: "Arusha Airport".to_string(),
                iata: "ARK".to_string(),
                icao: "HTAR".to_string(),
                city: "Arusha".to_string(),
            },
            AirportBrief {
                id: 1194,
                name: "Mwanza Airport".to_string(),
                iata: "MWZ".to_string(),
                icao: "HTMW".to_string(),
                city: "Mwanza".to_string(),
            },
        ],
        "KE" | "KEN" => vec![
            AirportBrief {
                id: 1180,
                name: "Jomo Kenyatta International Airport".to_string(),
                iata: "NBO".to_string(),
                icao: "HKJK".to_string(),
                city: "Nairobi".to_string(),
            },
            AirportBrief {
                id: 1181,
                name: "Moi International Airport".to_string(),
                iata: "MBA".to_string(),
                icao: "HKMO".to_string(),
                city: "Mombasa".to_string(),
            },
        ],
        "ZA" | "ZAF" => vec![
            AirportBrief {
                id: 871,
                name: "O.R. Tambo International Airport".to_string(),
                iata: "JNB".to_string(),
                icao: "FAJS".to_string(),
                city: "Johannesburg".to_string(),
            },
            AirportBrief {
                id: 872,
                name: "Cape Town International Airport".to_string(),
                iata: "CPT".to_string(),
                icao: "FACT".to_string(),
                city: "Cape Town".to_string(),
            },
            AirportBrief {
                id: 873,
                name: "King Shaka International Airport".to_string(),
                iata: "DUR".to_string(),
                icao: "FALE".to_string(),
                city: "Durban".to_string(),
            },
        ],
        "EG" | "EGY" => vec![
            AirportBrief {
                id: 850,
                name: "Cairo International Airport".to_string(),
                iata: "CAI".to_string(),
                icao: "HECA".to_string(),
                city: "Cairo".to_string(),
            },
            AirportBrief {
                id: 851,
                name: "Hurghada International Airport".to_string(),
                iata: "HRG".to_string(),
                icao: "HEGN".to_string(),
                city: "Hurghada".to_string(),
            },
            AirportBrief {
                id: 852,
                name: "Sharm el-Sheikh International Airport".to_string(),
                iata: "SSH".to_string(),
                icao: "HESH".to_string(),
                city: "Sharm el-Sheikh".to_string(),
            },
        ],
        // Oceania
        "AU" | "AUS" => vec![
            AirportBrief {
                id: 756,
                name: "Sydney Kingsford Smith Airport".to_string(),
                iata: "SYD".to_string(),
                icao: "YSSY".to_string(),
                city: "Sydney".to_string(),
            },
            AirportBrief {
                id: 757,
                name: "Melbourne Airport".to_string(),
                iata: "MEL".to_string(),
                icao: "YMML".to_string(),
                city: "Melbourne".to_string(),
            },
            AirportBrief {
                id: 758,
                name: "Brisbane Airport".to_string(),
                iata: "BNE".to_string(),
                icao: "YBBN".to_string(),
                city: "Brisbane".to_string(),
            },
            AirportBrief {
                id: 759,
                name: "Perth Airport".to_string(),
                iata: "PER".to_string(),
                icao: "YPPH".to_string(),
                city: "Perth".to_string(),
            },
        ],
        "NZ" | "NZL" => vec![
            AirportBrief {
                id: 776,
                name: "Auckland Airport".to_string(),
                iata: "AKL".to_string(),
                icao: "NZAA".to_string(),
                city: "Auckland".to_string(),
            },
            AirportBrief {
                id: 777,
                name: "Wellington International Airport".to_string(),
                iata: "WLG".to_string(),
                icao: "NZWN".to_string(),
                city: "Wellington".to_string(),
            },
            AirportBrief {
                id: 778,
                name: "Christchurch International Airport".to_string(),
                iata: "CHC".to_string(),
                icao: "NZCH".to_string(),
                city: "Christchurch".to_string(),
            },
        ],
        // South America
        "BR" | "BRA" => vec![
            AirportBrief {
                id: 829,
                name: "São Paulo/Guarulhos International Airport".to_string(),
                iata: "GRU".to_string(),
                icao: "SBGR".to_string(),
                city: "São Paulo".to_string(),
            },
            AirportBrief {
                id: 830,
                name: "Rio de Janeiro/Galeão International Airport".to_string(),
                iata: "GIG".to_string(),
                icao: "SBGL".to_string(),
                city: "Rio de Janeiro".to_string(),
            },
            AirportBrief {
                id: 831,
                name: "Brasília International Airport".to_string(),
                iata: "BSB".to_string(),
                icao: "SBBR".to_string(),
                city: "Brasília".to_string(),
            },
        ],
        "MX" | "MEX" => vec![
            AirportBrief {
                id: 796,
                name: "Mexico City International Airport".to_string(),
                iata: "MEX".to_string(),
                icao: "MMMX".to_string(),
                city: "Mexico City".to_string(),
            },
            AirportBrief {
                id: 797,
                name: "Cancún International Airport".to_string(),
                iata: "CUN".to_string(),
                icao: "MMUN".to_string(),
                city: "Cancún".to_string(),
            },
        ],
        // Middle East
        "AE" | "ARE" => vec![
            AirportBrief {
                id: 885,
                name: "Dubai International Airport".to_string(),
                iata: "DXB".to_string(),
                icao: "OMDB".to_string(),
                city: "Dubai".to_string(),
            },
            AirportBrief {
                id: 886,
                name: "Abu Dhabi International Airport".to_string(),
                iata: "AUH".to_string(),
                icao: "OMAA".to_string(),
                city: "Abu Dhabi".to_string(),
            },
        ],
        "SA" | "SAU" => vec![
            AirportBrief {
                id: 880,
                name: "King Khalid International Airport".to_string(),
                iata: "RUH".to_string(),
                icao: "OERK".to_string(),
                city: "Riyadh".to_string(),
            },
            AirportBrief {
                id: 881,
                name: "King Abdulaziz International Airport".to_string(),
                iata: "JED".to_string(),
                icao: "OEJN".to_string(),
                city: "Jeddah".to_string(),
            },
        ],
        // Other
        "RU" | "RUS" => vec![
            AirportBrief {
                id: 169,
                name: "Sheremetyevo International Airport".to_string(),
                iata: "SVO".to_string(),
                icao: "UUEE".to_string(),
                city: "Moscow".to_string(),
            },
            AirportBrief {
                id: 170,
                name: "Domodedovo International Airport".to_string(),
                iata: "DME".to_string(),
                icao: "UUDD".to_string(),
                city: "Moscow".to_string(),
            },
            AirportBrief {
                id: 171,
                name: "Pulkovo Airport".to_string(),
                iata: "LED".to_string(),
                icao: "ULLP".to_string(),
                city: "Saint Petersburg".to_string(),
            },
        ],
        "KR" | "KOR" => vec![
            AirportBrief {
                id: 238,
                name: "Incheon International Airport".to_string(),
                iata: "ICN".to_string(),
                icao: "RKSI".to_string(),
                city: "Seoul".to_string(),
            },
            AirportBrief {
                id: 239,
                name: "Gimpo International Airport".to_string(),
                iata: "GMP".to_string(),
                icao: "RKSS".to_string(),
                city: "Seoul".to_string(),
            },
        ],
        "SG" | "SGP" => vec![AirportBrief {
            id: 256,
            name: "Singapore Changi Airport".to_string(),
            iata: "SIN".to_string(),
            icao: "WSSS".to_string(),
            city: "Singapore".to_string(),
        }],
        "TH" | "THA" => vec![
            AirportBrief {
                id: 253,
                name: "Suvarnabhumi Airport".to_string(),
                iata: "BKK".to_string(),
                icao: "VTBS".to_string(),
                city: "Bangkok".to_string(),
            },
            AirportBrief {
                id: 254,
                name: "Don Mueang International Airport".to_string(),
                iata: "DMK".to_string(),
                icao: "VTBD".to_string(),
                city: "Bangkok".to_string(),
            },
        ],
        _ => vec![],
    }
}

/// Get airport suggestions for a country name or code
pub fn search_airports(query: &str) -> Vec<(super::Country, Vec<AirportBrief>)> {
    let query_lower = query.to_lowercase();

    // Map of country codes to names for searching
    let country_mappings = vec![
        ("CA", "Canada"),
        ("US", "United States"),
        ("GB", "United Kingdom"),
        ("DE", "Germany"),
        ("FR", "France"),
        ("ES", "Spain"),
        ("IT", "Italy"),
        ("NL", "Netherlands"),
        ("JP", "Japan"),
        ("CN", "China"),
        ("IN", "India"),
        ("TZ", "Tanzania"),
        ("KE", "Kenya"),
        ("ZA", "South Africa"),
        ("EG", "Egypt"),
        ("AU", "Australia"),
        ("NZ", "New Zealand"),
        ("BR", "Brazil"),
        ("MX", "Mexico"),
        ("AE", "United Arab Emirates"),
        ("SA", "Saudi Arabia"),
        ("RU", "Russia"),
        ("KR", "South Korea"),
        ("SG", "Singapore"),
        ("TH", "Thailand"),
    ];

    let mut results = Vec::new();

    for (code, name) in country_mappings {
        if code.to_lowercase().contains(&query_lower) || name.to_lowercase().contains(&query_lower)
        {
            let airports = get_popular_airports(code);
            if !airports.is_empty() {
                let country = super::Country {
                    id: 0,
                    name: super::CountryName {
                        default_name: name.to_string(),
                        full: name.to_string(),
                    },
                    code: super::CountryCode {
                        alpha2: code.to_string(),
                        alpha3: "".to_string(),
                    },
                };
                results.push((country, airports));
            }
        }
    }

    results
}
