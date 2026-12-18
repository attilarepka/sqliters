CREATE TABLE z_archive (
    archive_id INTEGER PRIMARY KEY,
    collection TEXT NOT NULL,
    imported_at TEXT,
    note TEXT
);
INSERT INTO z_archive VALUES
    (1, 'Old maps', '2022-01-15', 'Retained for reference'),
    (2, 'Field notes', '2023-08-03', 'Imported from a local catalog');

CREATE TABLE albums (
    album_id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    release_year INTEGER,
    genre TEXT,
    label TEXT,
    producer TEXT,
    format TEXT,
    rating INTEGER,
    notes TEXT
);
INSERT INTO albums VALUES
    (1, 'Blue Lantern', 'Mira Sol', 2021, 'Jazz', 'Northstar', 'A. Rowan', 'LP', 9, 'Live room take'),
    (2, 'Quiet Maps', 'The Copper Lines', 2019, 'Indie', 'Daybreak', 'J. Vale', 'CD', 8, 'Remastered'),
    (3, 'Glass Garden', 'Juniper Vale', 2020, 'Folk', 'Northstar', 'A. Rowan', 'Digital', 8, 'Acoustic set'),
    (4, 'Open Water', 'Mira Sol', 2018, 'Jazz', 'Harborlight', 'R. Chen', 'LP', 10, 'Studio edition'),
    (5, 'Paper Satellites', 'The Copper Lines', 2022, 'Indie', 'Daybreak', 'J. Vale', 'Digital', 9, 'Bonus track'),
    (6, 'Small Hours', 'Juniper Vale', 2017, 'Folk', 'Fieldwork', 'R. Chen', 'CD', 7, 'First pressing'),
    (7, 'Soft Geometry', 'Mira Sol', 2023, 'Jazz', 'Northstar', 'A. Rowan', 'Digital', 9, 'Instrumental mix'),
    (8, 'Tidal Lines', 'The Copper Lines', 2016, 'Indie', 'Harborlight', 'J. Vale', 'LP', 8, 'Live room take'),
    (9, 'Weather Station', 'Juniper Vale', 2024, 'Folk', 'Fieldwork', 'R. Chen', 'Digital', 10, 'Acoustic set'),
    (10, 'Night Orchard', 'Mira Sol', 2015, 'Jazz', 'Northstar', 'A. Rowan', 'CD', 8, 'Remastered'),
    (11, 'Bright Machines', 'The Copper Lines', 2021, 'Indie', 'Daybreak', 'J. Vale', 'LP', 9, 'Studio edition'),
    (12, 'Thread and Timber', 'Juniper Vale', 2019, 'Folk', 'Fieldwork', 'R. Chen', 'Digital', 7, 'Bonus track'),
    (13, 'Silver Current', 'Mira Sol', 2022, 'Jazz', 'Harborlight', 'A. Rowan', 'LP', 10, 'First pressing'),
    (14, 'Borrowed Light', 'The Copper Lines', 2018, 'Indie', 'Daybreak', 'J. Vale', 'CD', 8, 'Instrumental mix'),
    (15, 'Wildflower Signal', 'Juniper Vale', 2020, 'Folk', 'Fieldwork', 'R. Chen', 'Digital', 9, 'Live room take'),
    (16, 'After the Rain', 'Mira Sol', 2017, 'Jazz', 'Northstar', 'A. Rowan', 'CD', 8, 'Acoustic set'),
    (17, 'Common Ground', 'The Copper Lines', 2023, 'Indie', 'Harborlight', 'J. Vale', 'LP', 10, 'Remastered'),
    (18, 'Lantern Room', 'Juniper Vale', 2016, 'Folk', 'Fieldwork', 'R. Chen', 'Digital', 7, 'Studio edition'),
    (19, 'Blue Meridian', 'Mira Sol', 2024, 'Jazz', 'Northstar', 'A. Rowan', 'Digital', 9, 'Bonus track'),
    (20, 'Hidden Signals', 'The Copper Lines', 2015, 'Indie', 'Daybreak', 'J. Vale', 'CD', 8, 'First pressing'),
    (21, 'Long Way Home', 'Juniper Vale', 2021, 'Folk', 'Fieldwork', 'R. Chen', 'LP', 9, 'Instrumental mix'),
    (22, 'Circles in Snow', 'Mira Sol', 2019, 'Jazz', 'Harborlight', 'A. Rowan', 'Digital', 10, 'Live room take'),
    (23, 'Summer Archive', 'The Copper Lines', 2020, 'Indie', 'Daybreak', 'J. Vale', 'LP', 8, 'Acoustic set'),
    (24, 'A Place to Begin', 'Juniper Vale', 2018, 'Folk', 'Fieldwork', 'R. Chen', 'CD', 7, 'Remastered'),
    (25, 'Distant Signals', 'Mira Sol', 2023, 'Jazz', 'Northstar', 'A. Rowan', 'LP', 9, 'Studio edition'),
    (26, 'Little Engines', 'The Copper Lines', 2017, 'Indie', 'Harborlight', 'J. Vale', 'Digital', 8, 'Bonus track'),
    (27, 'Cedar and Stone', 'Juniper Vale', 2022, 'Folk', 'Fieldwork', 'R. Chen', 'LP', 10, 'First pressing'),
    (28, 'Morning Window', 'Mira Sol', 2016, 'Jazz', 'Northstar', 'A. Rowan', 'CD', 8, 'Instrumental mix'),
    (29, 'Electric Meadow', 'The Copper Lines', 2024, 'Indie', 'Daybreak', 'J. Vale', 'Digital', 9, 'Live room take'),
    (30, 'The Quiet Field', 'Juniper Vale', 2015, 'Folk', 'Fieldwork', 'R. Chen', 'CD', 7, 'Acoustic set'),
    (31, 'Driftwood Radio', 'Mira Sol', 2020, 'Jazz', 'Harborlight', 'A. Rowan', 'LP', 10, 'Remastered'),
    (32, 'Past the Pines', 'The Copper Lines', 2019, 'Indie', 'Daybreak', 'J. Vale', 'Digital', 8, 'Studio edition');

CREATE TABLE artists (
    artist_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    home_city TEXT,
    active_since INTEGER,
    members INTEGER,
    website TEXT
);
INSERT INTO artists VALUES
    (1, 'Mira Sol', 'Portland', 2012, 1, 'mirasol.example'),
    (2, 'The Copper Lines', 'Bristol', 2010, 4, 'copperlines.example'),
    (3, 'Juniper Vale', 'Oslo', 2015, 1, 'junipervale.example'),
    (4, 'Paper Coast', 'Halifax', 2008, 3, 'papercoast.example'),
    (5, 'Amber Relay', 'Leeds', 2017, 5, 'amberrelay.example'),
    (6, 'Low Tides', 'Dublin', 2011, 4, 'lowtides.example'),
    (7, 'Cedar House', 'Auckland', 2014, 2, 'cedarhouse.example'),
    (8, 'Cloud Atlas', 'Reykjavik', 2009, 3, 'cloudatlas.example'),
    (9, 'Northbound', 'Glasgow', 2018, 4, 'northbound.example'),
    (10, 'Golden Hourglass', 'Lyon', 2013, 2, 'goldenhourglass.example'),
    (11, 'Quiet Current', 'Seattle', 2016, 1, 'quietcurrent.example'),
    (12, 'Signal Bloom', 'Tallinn', 2020, 3, 'signalbloom.example');

CREATE TABLE customers (
    customer_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    city TEXT,
    country TEXT,
    tier TEXT,
    joined_on TEXT
);
INSERT INTO customers VALUES
    (1, 'Avery Lane', 'Portland', 'US', 'Gold', '2021-03-14'),
    (2, 'Rory Ellis', 'Bristol', 'UK', 'Silver', '2020-07-22'),
    (3, 'Sam Kwon', 'Seoul', 'KR', 'Gold', '2022-01-09'),
    (4, 'Noor Haddad', 'Amman', 'JO', 'Bronze', '2019-10-30'),
    (5, 'Remy Laurent', 'Lyon', 'FR', 'Silver', '2023-04-18');

CREATE TABLE countries (
    country_code TEXT PRIMARY KEY,
    country_name TEXT NOT NULL,
    region TEXT,
    currency TEXT
);
INSERT INTO countries VALUES
    ('CA', 'Canada', 'North America', 'CAD'),
    ('EE', 'Estonia', 'Europe', 'EUR'),
    ('FR', 'France', 'Europe', 'EUR'),
    ('GB', 'United Kingdom', 'Europe', 'GBP'),
    ('IS', 'Iceland', 'Europe', 'ISK'),
    ('JP', 'Japan', 'Asia', 'JPY'),
    ('KR', 'South Korea', 'Asia', 'KRW'),
    ('NZ', 'New Zealand', 'Oceania', 'NZD'),
    ('US', 'United States', 'North America', 'USD');

CREATE TABLE employees (
    employee_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    role TEXT,
    office TEXT,
    started_on TEXT
);
INSERT INTO employees VALUES
    (1, 'Taylor Reed', 'Curator', 'North', '2018-02-01'),
    (2, 'Morgan Ives', 'Archivist', 'Central', '2020-09-12'),
    (3, 'Casey Park', 'Buyer', 'South', '2022-06-05'),
    (4, 'Jamie Noor', 'Analyst', 'North', '2019-11-19');

CREATE TABLE genres (
    genre_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    parent_genre TEXT,
    description TEXT
);
INSERT INTO genres VALUES
    (1, 'Jazz', 'Instrumental', 'Improvised ensemble music'),
    (2, 'Indie', 'Popular', 'Independent contemporary music'),
    (3, 'Folk', 'Acoustic', 'Song-led traditional influences'),
    (4, 'Ambient', 'Electronic', 'Atmospheric soundscapes'),
    (5, 'Classical', 'Orchestral', 'Composed concert music'),
    (6, 'Electronic', 'Popular', 'Synthesized and sampled music');

CREATE TABLE instruments (
    instrument_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    family TEXT,
    origin TEXT,
    acoustic INTEGER
);
INSERT INTO instruments VALUES
    (1, 'Piano', 'Keyboard', 'Italy', 1),
    (2, 'Trumpet', 'Brass', 'France', 1),
    (3, 'Cello', 'Strings', 'Italy', 1),
    (4, 'Synthesizer', 'Electronic', 'Japan', 0),
    (5, 'Frame drum', 'Percussion', 'Middle East', 1),
    (6, 'Clarinet', 'Woodwind', 'Germany', 1);

CREATE TABLE invoice_items (
    item_id INTEGER PRIMARY KEY,
    invoice_id INTEGER REFERENCES invoices(invoice_id),
    album_id INTEGER REFERENCES albums(album_id),
    quantity INTEGER,
    unit_price REAL,
    discount REAL
);
INSERT INTO invoice_items VALUES
    (1, 1, 1, 1, 14.50, 0.00),
    (2, 1, 4, 2, 12.00, 1.50),
    (3, 2, 3, 1, 10.00, 0.00),
    (4, 2, 7, 1, 16.25, 0.00),
    (5, 3, 9, 3, 11.50, 2.00);

CREATE TABLE invoices (
    invoice_id INTEGER PRIMARY KEY,
    customer_id INTEGER REFERENCES customers(customer_id),
    invoice_date TEXT,
    billing_city TEXT,
    total REAL,
    paid INTEGER
);
INSERT INTO invoices VALUES
    (1, 1, '2024-01-15', 'Portland', 38.50, 1),
    (2, 2, '2024-02-03', 'Bristol', 26.25, 1),
    (3, 3, '2024-02-19', 'Seoul', 32.50, 0),
    (4, 4, '2024-03-08', 'Amman', 18.00, 1);

CREATE TABLE labels (
    label_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    founded INTEGER,
    headquarters TEXT,
    catalog_size INTEGER
);
INSERT INTO labels VALUES
    (1, 'Northstar', 2004, 'Portland', 84),
    (2, 'Daybreak', 1998, 'Bristol', 126),
    (3, 'Fieldwork', 2011, 'Oslo', 47),
    (4, 'Harborlight', 2007, 'Halifax', 63);

CREATE TABLE playlists (
    playlist_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    owner TEXT,
    track_count INTEGER,
    is_public INTEGER
);
INSERT INTO playlists VALUES
    (1, 'Early light', 'Avery Lane', 18, 1),
    (2, 'Slow afternoon', 'Rory Ellis', 24, 1),
    (3, 'Night drive', 'Sam Kwon', 31, 0),
    (4, 'Small rooms', 'Noor Haddad', 12, 1);

CREATE TABLE studios (
    studio_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    city TEXT,
    rooms INTEGER,
    opened INTEGER
);
INSERT INTO studios VALUES
    (1, 'North Room', 'Portland', 3, 2009),
    (2, 'Lantern Works', 'Bristol', 2, 2014),
    (3, 'Field House', 'Oslo', 4, 2011);

CREATE TABLE tracks (
    track_id INTEGER PRIMARY KEY,
    album_id INTEGER REFERENCES albums(album_id),
    title TEXT NOT NULL,
    duration_seconds INTEGER,
    track_number INTEGER,
    composer TEXT
);
INSERT INTO tracks VALUES
    (1, 1, 'First Light', 242, 1, 'Mira Sol'),
    (2, 1, 'Open Window', 318, 2, 'Mira Sol'),
    (3, 1, 'Blue Lantern', 276, 3, 'Mira Sol'),
    (4, 2, 'Quiet Maps', 221, 1, 'The Copper Lines'),
    (5, 2, 'Side Street', 255, 2, 'The Copper Lines'),
    (6, 3, 'Glass Garden', 287, 1, 'Juniper Vale'),
    (7, 3, 'Greenhouse', 304, 2, 'Juniper Vale'),
    (8, 4, 'Open Water', 342, 1, 'Mira Sol'),
    (9, 4, 'Low Horizon', 231, 2, 'Mira Sol'),
    (10, 5, 'Paper Satellites', 265, 1, 'The Copper Lines'),
    (11, 6, 'Small Hours', 249, 1, 'Juniper Vale'),
    (12, 7, 'Soft Geometry', 301, 1, 'Mira Sol');

CREATE TABLE venues (
    venue_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    city TEXT,
    capacity INTEGER,
    indoor INTEGER
);
INSERT INTO venues VALUES
    (1, 'River Hall', 'Portland', 850, 1),
    (2, 'Copper House', 'Bristol', 420, 1),
    (3, 'Open Field', 'Oslo', 2400, 0),
    (4, 'Harbor Stage', 'Halifax', 1200, 0);

CREATE TABLE composers (
    composer_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    period TEXT,
    country TEXT,
    works_catalogued INTEGER
);
INSERT INTO composers VALUES
    (1, 'Mira Sol', 'Contemporary', 'US', 48),
    (2, 'Juniper Vale', 'Contemporary', 'NO', 32),
    (3, 'Ari Rowan', 'Modern', 'CA', 76),
    (4, 'Jules Vale', 'Modern', 'UK', 54);

CREATE TABLE listening_sessions (
    session_id INTEGER PRIMARY KEY,
    customer_id INTEGER,
    started_at TEXT,
    device TEXT,
    minutes_listened INTEGER,
    completed INTEGER
);
INSERT INTO listening_sessions VALUES
    (1, 1, '2024-03-10 08:15', 'Desktop', 42, 1),
    (2, 2, '2024-03-10 19:40', 'Mobile', 28, 0),
    (3, 3, '2024-03-11 12:05', 'Tablet', 61, 1),
    (4, 4, '2024-03-12 21:30', 'Mobile', 37, 1);

CREATE TABLE reviews (
    review_id INTEGER PRIMARY KEY,
    album_id INTEGER REFERENCES albums(album_id),
    reviewer TEXT,
    score INTEGER,
    review_text TEXT,
    created_at TEXT
);
INSERT INTO reviews VALUES
    (1, 1, 'Avery Lane', 5, 'Warm and spacious', '2024-01-05'),
    (2, 4, 'Rory Ellis', 4, 'A thoughtful set', '2024-01-18'),
    (3, 7, 'Sam Kwon', 5, 'Bright without rushing', '2024-02-02'),
    (4, 9, 'Noor Haddad', 4, 'Beautifully arranged', '2024-02-21');
