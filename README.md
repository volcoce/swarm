# Swarm

A native Rust prototype for exploring a world as a lone survivor. Each game creates a different planet, with continents, seas and climates. The player picks a place on it, starts there and walks as far as they want at human scale: one tile is 2 m wide, one level is 2 m high, and the heights and slopes are the true ones. Macroquad handles the window, rendering and input. The world, map generation and movement modules run independently of the graphics context, so another view could be added without touching the rules. No browser or web runtime is needed.

At 1280 × 800 logical pixels the starting view spans about 40 columns, and `Tab` shows the 2 km around the player. Trees, boulders and open water block movement. Digging, gathering, factories and combat are outside this milestone.

## Planet

A seed from 0 to 65535 decides everything. The same seed gives the same planet, and the same place gives the same ground, on every computer. Start with `cargo run --release --locked -- --seed 263` to see a planet again, and add `--area 162,-132` to play near a tile directly. The debug panel (`I`) shows the full address of the start, next to **Start**, such as `--area 102,114,-200,110,-120,-10`, which opens exactly that ground again.

The planet is a map of 512 × 512 tiles of about 80 km, as wide as the Earth. Each step follows from the ones before it:

- **Plates:** twelve plates carry the continents and the sea bed for three ages, and each age breaks the crust along other lines. Sea bed is born where plates part, sinks deeper as it ages, and dives under its neighbor where they meet, which raises coastal ranges and arcs of volcanoes. Continents that collide slow each other down and fold into high ranges. Ranges of the first ages end up far from any border, worn down to round hills. Hot spots stay in place and leave rows of islands behind them. The largest continent is beginning to break along a sunken valley. Planets that lack one of these are drawn again. The sea surrounds the map.
- **Winds:** they are computed for July and for January from the pressure of the air, which sinks around 30 degrees and rises near the equator and around 60. The belts move toward the air that holds the most heat and moisture, which lies far inland in summer over a wide continent. Land is hotter than the sea in summer and colder in winter, and rain heats the air above it. The air answers to this heat over thousands of kilometers, which bends the winds and makes monsoons, and rain and winds are computed three times in turn. The rotation of the planet turns them aside, and the air goes around mountains. The map shows one day of each season, with its storms.
- **Currents:** the winds push the water, and the equation of its vorticity is followed step by step on a grid of 256 × 256. Wide circles form in each ocean, with narrow and fast currents along its western side that bend and shed eddies. The water carries its heat along, so currents warm or cool the coasts, and cold water rises where the wind pushes the surface away from the land.
- **Temperature:** it follows the latitude, the height, the currents and the way the air has come. West coasts have mild winters and the east of a continent has harsh ones.
- **Rain:** the air takes up water over the sea, more over warm water, and carries it with the winds of each season. It falls where the air rises, meets cold air or climbs a mountain, and air that comes down on the far side stays dry for a while. Plants and soil give part of it back to the air, more when it is warm. High pressure, cold water and air that flows toward the equator hold it back. Outside the tropics, storms bring their own rain where cold and warm air meet, even under high pressure. Their path follows the sun, and mountains hide the land behind them for a short way only.
- **The ages:** when a world is made, its rivers work for about five million years, in six steps. Relief and rain give the flow, the flow and the slope give the erosion, and the mud fills hollows and plains, which changes the relief for the next step. Soft rock wears faster, plants hold the ground back and grow best on mud, and the crust rises where it gets lighter. Nothing of this runs during play. The map of the planet has a layer for the deposits.
- **The last 8,000 years:** since the sea came up to where it is, each great river has built a delta. Its size follows from the load of the river, by the BQART formula of Syvitski and Milliman (2007), with a share of a quarter that stays at the mouth, chosen from the deltas of the Earth. On the real Earth, whose own relief is kept, this load comes out within 40 % for the Mississippi, the Ganges, the Yangtze and the Yellow River, less than half of the real one for the Danube, and far too high for the Niger, the Congo and the Paraná. The arms of a delta part, grow and close one after the other, as described below.
- **Rivers of a region:** they are not drawn, they come from water that runs over the relief. The planet is cut into countries of 3 × 3 tiles, with one of its own for each great mouth. In each country, rain runs downhill over cells of 640 m, digs valleys and lays down mud for 14 ages. The wide valley of each great river is there from the start, so that it takes the way that the map of the planet shows. In a delta, 80 centuries follow: mud lifts a river with its banks until it breaks out toward a shorter way to the sea, the shorter of two arms takes more and more of the water, those without water close, and each mouth builds land around it, in shallow bays close to the river first, so that the arms spread like a fan. Waves smooth the coast, and no delta covers more than about 5,000 km². Arms share the same cells, so they can part and meet but never cross.
- **From one country to the next:** both sides find the same crossing places, great rivers on their own way and small waters at the lowest pass, and they agree on how much water goes through. Steps in the ground between two countries are spread over 15 km.
- **Bends and islands:** the bends move as in the model of Howard and Knutson (1984), cut through their necks and leave old arms behind. How fast they move is our own choice. Each river keeps to a belt of its own, so bends never run into another river or over the coast. A great river leaves sand in its middle and goes around an island where there is old mud, where it comes to flatter ground and loses its force, and just below a river that joins it. Chance chooses the exact place, the length, the width and the form of an island, and how the water parts around it. An island is hardly higher than its river: floods cover its low sand, where alders, willows and poplars grow, and only the heart of a wide one stays dry. A stream that comes to an old arm ends in it, and the arm runs into the river. The Earth has none of this: its rivers follow the true relief.
- **One line for each river:** every closer map and the ground itself show the rivers of the region with the same lines and the width of their water. Each one runs until it meets a larger river, a lake, the sea or the edge of its region.
- **Water:** rivers rise on high ground and run downhill to the sea, through lakes. Part of the rain dries up first, most of all in hot and dry land. A lake that dries as fast as it fills shrinks until both are equal. No river leaves it, and it is salty. This is how the Caspian comes out salty on the Earth, and the Great Lakes fresh. The Aral Sea and the Great Salt Lake come out fresh, because our rain is too high there. A low lake next to the sea is brackish.
- **Climates:** each place gets one of the 30 climates of Köppen, from the temperature and the rain of its summer and its winter.
- **Biomes:** they are those of [Dwarf Fortress](https://dwarffortresswiki.org/index.php/Biome), without its good, evil and savage surroundings. The climate comes first, and height, drainage and salt choose among the biomes that it allows. The limits are those of Dwarf Fortress on its own scales of rain, drainage and temperature. The way from millimeters and degrees to these scales is ours, so that its deserts and grasslands end where those of Köppen do. A glacier also needs a summer that cannot melt it. Mountains under snow and beaches are added.

Simplified: there are two seasons and no months in between, the pressure of the air is a formula and not a full simulation of the atmosphere, the currents have one depth and do not change with the seasons, and the storms on the maps of the wind are drawn from noise. The rain counts their mean path and not each of them. The map is flat, so land near the poles looks as wide as at the equator. Ideas such as evaporation and dry air on the way down come from reading [Azgaar's Fantasy Map Generator](https://github.com/Azgaar/Fantasy-Map-Generator) (MIT license), and the exact limits of the biomes from reading [DFHack](https://github.com/DFHack/dfhack) (Zlib license). None of their code is used.

## Earth

`E` on the planet, or `cargo run --release --locked -- --earth`, opens the real Earth. Only its relief, its sea bed, its lakes and its plates are given. Winds, currents, temperature, rain, climates, rivers and biomes come from the same rules as everywhere else, with no special case. The constants of these rules were adjusted on it, so the results below show how well the rules can fit. To test the rules on ground that they had not seen, the constants were also adjusted from a random start on Europe, Africa, Asia and Oceania alone. They reached 80 % there, and then 72 % on the two Americas (61 % before). That is the better guess for another planet. This test was made before the last changes to the rain and has not been run again. With two seasons only, the real temperature and rain would themselves give 92 %.

| Compared with measurements | Result |
| --- | --- |
| Main group of Köppen, without Antarctica | right on 77.5 % of the land |
| Exact climate among 30, without Antarctica | right on 51 % of the land |
| Temperature of the year | 2.4 °C off on average |
| Rain of the year | 739 mm on average for 795 mm measured, 365 mm off in a given place |
| Wind over the sea, where it blows over 3 m/s | within 45 degrees on 88 % of the sea in July and 84 % in January |
| Strong currents away from the equator | within 45 degrees on 77 % of their surface |
| Family of biomes | right on 46 % of the land |

Known faults: Somalia, northern China and Patagonia are too wet, summers are too wet and winters too dry in eastern North America and southern China, the Mediterranean summer is not dry enough, and the south of Brazil lacks rain, and the sea off Peru, California and Namibia is not cold enough. On the map of the planet, great rivers often take another way than the real ones, because one tile is up to 78 km wide. Closer maps find them again from the true relief, with the amount of water that our rain gives. Marshes are too rare on the maps of whole planets. Rock is guessed from the relief. The movement of plates cannot be tested from the Earth of today. Instead, four planets of our own were compared with it: they have about the same share of land and of high ground, but no plateau as high as Tibet.

Closer maps use a finer relief, with one measure every 3.7 km, and the real lakes. Coasts, islands, ranges and valleys are therefore the true ones down to the region, and a district keeps its large shapes. What is smaller than 3.7 km is ours. Maps of the Earth keep true proportions, except near the poles.

The relief in `src/mapgen/earth.png` is a mean of ETOPO1 (NOAA, public domain), and its plates come from PB2002 (Bird, 2003). The finer relief in `src/mapgen/relief.bin` (6.3 MB) is ETOPO 2022 (NOAA, public domain) at 2 minutes of arc, with the lakes of Natural Earth (public domain). The measurements are not in the repository: temperature and rain from CRU CL 2.0 (New et al., 2002), climates from Beck et al. (2023, CC BY 4.0), winds from QuikSCAT, sea temperature from ERSST v5, currents from OSCAR, rivers from Natural Earth, and biomes from Ecoregions 2017 (Resolve, CC BY 4.0).

## From the planet to the ground

The player chooses a place on a single map, and the ground gets closer behind it in four steps. Every map of a world, on the Earth or not, reads the same ground: a coast, a range, a lake or a river stays where the map above shows it. A closer map only adds what was too small to show there, and never moves the mean height of the ground.

| Map | Width | One cell | What it adds |
| --- | --- | --- | --- |
| Country | 2600 km | 5 km | the shape of coasts and ranges |
| Region | 330 km | 640 m | ranges, valleys, coasts, rivers |
| District | 20 km | 40 m | hills, streams, small lakes |
| Ground | no limit | 2 m | slopes, banks, beaches, pools |

- **Relief and water:** the height of the ground is counted in meters all the way down. Rivers keep their course and their water from one map to the next, and their width follows their water: a river that carries a hundred times more is ten times as wide. Rivers wind, most of all on flat ground, and small ones join large ones in a curve. The sea climbs into their mouths: the water is salty, then brackish, then fresh, and a large river keeps the salt further out. Water never climbs. Steep ground breaks into ridges, and flat ground stays flat.
- **Lakes:** they come from the map of the planet. Small ones are only added where the ice of the last cold age dug the ground, as in Finland or Canada. Elsewhere, streams have had the time to cut a way out of the hollows.
- **Drainage:** it is never drawn from noise. It follows from the rock (lava and limestone are full of cracks, granite turns to clay), the slope, the water close by, the climate (a desert, frozen ground or too much rain) and the roots of plants. Hollows stay wet and tops dry.
- **Climate:** temperature falls with the height of each cell. Biomes change along the slopes, and the ground close to fresh water is greener. Marshes only form on flat ground next to water.
- **Start:** a place is suggested on every map, with water, slopes, woods and open land close together. Any land can be chosen. Landscapes have their true size, so it may take a long walk to see another one.
- **Underground:** the plates decide the rock, in four kinds of large province on a base of granite: sandstone and limestone under quiet lowlands, slate and gneiss under the young ranges, basalt over sandstone around the volcanoes and the sunken valleys, and bare granite under the old worn ranges. The layers are 15 to 40 levels thick, and valleys cut into the lower ones.
- **Caves:** there is a floor of caves every 10 levels, and sloped tunnels join them to each other. Limestone has the most. Few of them open to the sky: on average one entrance for about 3 km², and more in limestone hills. The rock and the relief decide where. Most entrances lie in limestone, at the foot of a steep slope or near a river, and some are holes in flat ground. Granite and slate have almost none. Each plot of 640 m has one at the most, and the one where the player starts always has one. The other caves wait for miners.
- **Ore:** it lies inside the rock and never on open ground, and shows in caves. Copper is found from 2 levels below the ground, coal from 6, iron from 12 and gold from 30. Coal only occurs in sandstone and limestone, and gold only in granite. Deposits grow larger and richer with depth and away from the start.
- **What the suggested place offers:** trees, plants to eat, fresh water and a cave with a little copper within a walk of about 160 m. On a few maps no cave lies close to water, and it is up to 300 m away. Iron, coal and gold must be looked for in depth, or further away. Harsh places may lack water, trees or a cave.

## Walking without limits

The ground is made while the player walks, in square plots of 640 m. Nine of them lie around the player at any time. When the player gets closer to one side, the next ones are made in the background, long before their edge comes into sight, and those left behind are forgotten.

- **No seams:** a plot depends only on the planet, the chosen start and its own position, never on the way that led there. Each one is drawn with a margin that belongs to its neighbors, and they agree on every height, river, biome and layer of rock.
- **It follows the map:** the ground comes from the district that was shown at the start, then from the districts around it, and from the regions beyond. Where two of them meet, one goes over into the other.
- **Coming back:** ground that was left is made again, and is the same as before. Once the player can dig or build, their changes will have to be kept.
- **The climate travels too:** temperature, rain and wind become those of the place where the player is.

Known limits: near the border of two countries, a river may carry more water than the next country expects, and then gets narrower there. Small streams near the edge of a region can differ in the next one. Tunnels do not cross from one plot to the next, but caves and rivers do. Hills and cliffs can still block the way, and there are no boats. Only rivers carry the swimmer: the sea has no currents near its coasts, and the water of a flood stands still outside of the river bed.

The generator is in `src/mapgen`, and `src/mapgen/atlas.rs` puts the plots together. The world is stored in pieces of 32 × 32 columns and slices of 8 levels, and a slice that is all rock or all air takes no room. The amounts are first guesses to adjust by playing.

## Plants

342 kinds of real plants grow on the ground: trees, bushes, flowers, grasses, ferns, mosses, mushrooms, reeds, vines and cacti. Among them are the crops, the vegetables and the fruit trees of Dwarf Fortress. They grow wild, as there are no people to farm them: rye on the steppes of Eurasia, potatoes in the Andes, watermelons at the edge of the Sahara. Those that only exist because of farmers, such as maize or soft wheat, grow where their wild parents do. The list is in `src/flora.rs`. Each one has its biomes, its climate, its height, the age it reaches, the light it needs, the way its seeds travel, the soil it likes and the part of the world it comes from.

- **Parts of the world:** plants evolve in six places and spread from there. Seas, high ranges, deserts and cold land hold them back, so the same climate has other plants on another continent. A saguaro grows in America and not in the Sahara. They mix where two parts meet, and a few strangers cross. On the Earth the six places are given, as its plates are. On other planets they are found from the land and the climate.
- **Place:** water gathers in hollows and runs off tops and slopes. Limestone lets it through, granite keeps it. A slope that faces the sun is warmer and drier. The banks of rivers and lakes have plants of their own, even in a desert, and no tree grows where the warmest month stays under 10 degrees, apart from a small grove near the start. In dry open land, trees keep to the hollows and the rivers.
- **Size:** a plant grows from a seed to the height of its kind, fast at first. Pointing at a plant tells its height, and whether it is young or old. A tree lets the player through until it is 2.5 m high.
- **Trees:** from 4 m high, a tree fills several tiles and levels at its real height, as in Dwarf Fortress: roots two levels down, a trunk, boughs, branches, and twigs that carry the leaves. Each kind has its shape. Firs end in a point, oaks spread, willows hang, acacias are flat, palms have a tuft on a bare trunk, and a saguaro has only arms. The leaves follow the seasons, and the fallen ones cover the ground under the crown. Only the trunk stands in the way: the player walks under the branches, and the crowns open around them. `R` and `F` cut the trees level by level, with the rings of the trunks above the ground and the roots below. Pointing at a tree in a cut names the part.
- **Broad trunks:** the trunk of a tree goes on thickening long after the tree has reached its height. Above 2.6 m across it fills 2 × 2 tiles, and nothing else grows there. Only old trees of the stoutest kinds come to that: baobabs, giant sequoias, coast redwoods, Sitka spruces, Douglas firs, sugi, cedars, kapoks, Brazil and paradise nuts, strangler figs, bald cypresses and ginkgos. Such a tree needs four level tiles away from ramps, or it stays on one. Of two trees too close to each other, the older one gets the room.
- **Needs:** each plant looks for light, water and food in the soil, and the scarcest of the three decides how fast it grows and whether it lives on. Crowns take the light of what stands below: a birch dies in the shade where a beech only waits. Roots take water and food a little beyond the crown, so trees thin each other out in dry or poor ground. Plants of dry lands drink less, plants that grow fast eat more, and those of sour soils make do with less. Alders, acacias, clover, peas and beans feed the soil around them. River banks and grasslands are rich, sand and high ground are poor. Each column of ground holds one plant.
- **Sun:** a year adds up the sunlight of the days on which plants grow, from the height of the sun at that latitude and date. Slopes turned toward the equator get more of it, and the others less, above all far from the equator. What is left under the crowns is a share of that, so the shaded side of a hill has the darkest woods. The debug panel tells how long the sun is up and how the slope lies (`src/sun.rs`). What the screen shows, such as the veil of the night or the crowns that open around the player, changes nothing for the plants.
- **Soil:** the rock and the rain give the ground its acidity: limestone and dry land are limy, granite and rainy land are acid, peat is very acid. Then every plant changes it where its leaves fall, over some decades. Spruces, pines and heather pull it toward acid, beeches less, and lindens, ashes and elms keep it mild. Limestone resists. Needles and tough leaves also pile up, while those of a maple or an ash rot within a year. Small seeds such as those of grass or birch rarely take root in a thick layer. Nuts and acorns do, and mosses, ferns, blueberries, heather and mushrooms live in it. Each plant has the span of acidity it stands, and it grows slowly or dies outside of it. All this fades again once the plants are gone: the litter within some decades, the acidity more slowly. The debug panel gives the acidity of the ground as a pH, its litter and the food that rot has given back.
- **Rot:** dead leaves and wood rot about twice as fast for ten degrees more, hardly at all where it is dry or frozen, and slowly under water. Leaves thus lie thick in the taiga and thin in the tropics. A part of what rots feeds the soil for some years, up to 30 % more than it holds by itself, and no more.
- **Grass and light:** grass and other low plants follow the same rules as the trees. In a dense shade there are about half as many as in the open, those that need light give way to ferns, and the rest stay small. The green of the ground fades there too, under old leaves or brown needles, and comes back once the tree is gone.
- **Gaps:** wherever a tree is gone, whatever took it, light and water come back. Herbs and the seeds of the neighbors settle first, young trees that waited in the shade shoot up, and the wood closes again after some decades.
- **Life:** ripe plants drop seeds around them, by wind, by beasts, at their foot, by their roots or along the water. A seed needs free ground, water and light. Trees shade each other: birches come first in the open, then beeches that stand the shade replace them. Plants die of age, or when they lack light, water or food for long. Where a kind is common its seedlings do worse, which leaves room for others.
- **Storms and fallen trunks:** the worst gust of each year decides how many trees fall, and the more so when the ground is full of water. They fall where the wind blew, side by side, and leave a gap in the wood. An old tree that dies may fall too, any way. Its trunk lies there for up to 16 m, first with its bark, then with moss, then rotten. That takes some decades, fewer for thin trunks and in a warm and damp climate. A step over one takes 1.5 times longer. Nothing grows below a trunk until its wood is soft (`src/fallen.rs`).
- **Fires:** the driest weeks of the year decide how many fires start. They cross savannas, grasslands and shrublands, and in a drought the old leaves of a wood. A fire runs with the wind of the dry season from tile to tile and stops at water and bare rock. It never goes further than 16 tiles from its start. Tall trees live through it. The ground stays black for a year or so, and the ash feeds it (`src/fire.rs`).
- **Seeds on the wind and on the water:** light seeds fall mostly on the side where the wind of the growing season blows, and not further than in calm air. When a river floods, it takes the seeds of alders, mangroves, lotus and the other plants of the water from its banks and leaves them up to 20 tiles further down. They follow the bed of their own river, and never cross a hill.
- **Late frosts:** the nights of the year are kept one by one. When it freezes while a kind is in flower, it bears less fruit, and its plants sow less for the same share. A flower dies between about -2 and -4 degrees, as [measured on apple trees](https://extension.psu.edu/orchard-frost-critical-temperatures-for-various-fruits), and clear calm nights are 3 degrees colder for the plants than for the air. So apricots and plums, which flower first, often lose a fifth or a third of their fruit where later kinds lose none. Needle trees, mushrooms and the flowers of January and February do not mind, and seeds from far away still come (`src/frost.rs`).
- **Silt and salt:** each flood leaves silt on the ground that it covers, more where the water is slow, and the soil feeds its plants better for some ten years. Banks are rich from the start, and gain little more. Brackish water also leaves salt, which most plants do not stand, apart from those of beaches, mangroves and salt marshes. Fresh floods and rain wash it out again.

The plants of a place have lived through 120 years before the game starts, so that woods hold all ages. After that they live through 5 years in each year of the game, once a year and everywhere, also where the player has not been. No tree closes a ramp.

These numbers are rounded from what the plants do on the Earth and were not measured one by one. The acidity that a plant stands comes from [EcoCrop](https://github.com/OpenCLIM/ecocrop) (FAO) for about 210 kinds and from the [PLANTS database](https://plants.usda.gov) (USDA) for about 40, and is estimated from where the plant lives for the other 90. The days under water come from the drainage that EcoCrop gives for about 220 kinds and from the tolerance of roots without air in the USDA database for about 40, turned into days with [the ranges known for trees](https://extension.sdstate.edu/sites/default/files/2024-06/P-00302.pdf), and are estimated for the other 80. What the litter does follows comparisons of forest trees ([Reich 2005](https://pure.psu.edu/en/publications/linking-litter-calcium-earthworms-and-soil-properties-a-common-ga/), [Augusto 2002](https://www.afs-journal.org/10.1051/forest:2002020), [Hong 2018](https://www.nature.com/articles/s41467-018-02970-1)), and is estimated from their relatives for the other plants. The pace of 5 years is a guess to adjust by playing. How often storms and fires strike, and how long a trunk lies there, are guesses too. The trunk of a fallen tree breaks where the ground changes level. Trees cannot be climbed or cut down yet. The cells of a tree are worked out from its kind, its height and its place (`src/timber.rs`), and are not stored in the world, apart from the tiles of a broad trunk on the ground. There are no animals, and plants do not give anything yet.

## Seasons

The time passes while the player walks. A day takes 20 minutes, a month 8 days and a year 96 days, and a game starts on the first morning of spring at the chosen place: in March where it is mild, up to two months later where the winter freezes, and half a year later south of the equator. In the tropics, it starts with the rainy season. `T` makes the time pass 60, 240 and then 960 times faster. The last one shows a whole year in two minutes. On the map (`Tab`), the seasons then pass over the whole landscape.

Everything follows from the summer and the winter that the planet computed for the place:

- **Temperature:** it swings between the winter and the summer of the place, with milder and colder spells of a few days, and between the day and the night. High ground is colder, by 2.7 degrees for each 490 m.
- **Rain and snow:** the rain of a year is the one of the climate. The wet season has more wet days, and water falls as snow below 1 degree. The wind turns from the one of July to the one of January.
- **Storms:** each climate has its own. Gales come from the meeting of cold and warm air, mostly in winter, and turn into blizzards when it freezes. Thunder breaks out on warm and damp afternoons, with soft flashes. Cyclones reach the coasts of hot seas at the end of summer, and the wind raises sand in the deserts. Storms bring their part of the rain of the year, not more.
- **Rivers:** rain and melting snow fill the ground, which gives the water back to the rivers, at once when it is full and slowly when it is not. Streams follow the weather and the rock of the place. Great rivers follow the climate of all the land that they come from, even far away. In a flood, the water turns brown, covers the ground that lies as low as the river, and runs deeper and faster in its bed. Shallow flood water can be waded. In a drought the bed shows along the banks, and small rivers dry up. The line of the weather tells when a river close to the player is in flood.
- **After the water:** the top of the ground holds the rain and the melting snow, and a flooded bank stays wet for one or two weeks. Mud dries faster in the heat, and lies longest in the thaw, when the ground below is still frozen. Sand hardly makes any, and roots and dead leaves give a better footing. At the end of each year, the plants get what the water did: how many days their roots were flooded while they grew, and how much water the soil held. Each of the 342 kinds stands a number of days under water, from one week for plants of dry land to months for willows and a year for reeds. Beyond that it grows less, then may die. A flood strikes once a year, although the plants live five years in it, and the years are kept, so that ground made again later has had the same floods (`src/tide.rs`).
- **Moist ground:** the water where the roots live is followed for each height, slope and rock, in the open and in a wood (`src/moist.rs`). Rain and melting snow fill it. Clay over granite and slate holds the water for long, and limestone, lava and sand let it sink within days. The sun dries the ground, much less under trees, while their deep roots drink more than grass. What is left decides how well plants grow in the year, how green the grass stays, how well the ground burns and how deep the mud gets.
- **Water table and springs:** what sinks fills the water table, which gives the water back over some six months. So rivers over limestone and lava keep running in the dry season, while those over granite rise and fall fast. Springs come out at the foot of a slope, mostly where tight rock stops the water, and their rills run down for up to 24 tiles, to the next water or until they sink away. They dry up weeks after the rivers, from the lower end, and never freeze. Plants next to water keep drinking in a drought, and the grass there stays green. The debug panel tells how full the ground under the mouse is, and how high the water table stands.
- **Wet caves:** when a flood covers the entrance of a cave, its water goes in over some days, up to 24 steps, and then leaves the deepest part first, within some weeks. The wet stone is darker, and a step there takes up to 1.3 times longer. No entrance ever closes, and a cave behind a wall of rock stays dry.
- **Walking:** a step takes up to 1.6 times longer in mud, 1.7 in shallow water, 1.3 up a ramp and 2.5 in deep snow. Only the worst of water, mud and snow counts. The search for a path counts the same times, so it goes around a muddy bank when that is quicker. When the way closes, the player looks for another path, or stops and says why.
- **Swimming:** all water can be entered. The player walks where it is shallow, and swims where it is deeper than 1.2 m, or where depth times speed is over 0.8 m² a second, which sweeps an adult off their feet. Swimming is 2.2 times slower than walking, and Shift helps there too. The depth and the speed of a river follow its water, as measured on real rivers: a brook is waded, a middle river runs at about 1 m a second in its middle and at half of that along its banks, and a flood makes it deeper and up to several times faster. The current carries the swimmer at its real speed, on the scale of a walker who goes 1.4 m a second. It carries nobody ashore, but it does carry them down waterfalls. The search for a path knows the current: it crosses a strong river downstream and never goes against one that is faster than the swimmer, who looks for a new path when the water has carried them away. Nothing drowns, tires or chills the player (`src/swim.rs`). Where banks are high, ramps lead out of the water.
- **Snow:** it piles up on the ground in patches and then everywhere, and melts by a few millimeters for each warm day. The sun does about half of that, as [glacier models](https://www.cambridge.org/core/product/2013F2D6B911401D67EA84728AF93629/core-reader) count it, so the snow goes first from the slopes that face it, and stays longest on those that turn away. The ground of each slope gets the water of its own snow, and its mud.
- **Ice:** it thickens on still and running water when it freezes for long. From 8 cm it carries the player, who swims when it melts. A river that rises in the thaw breaks its ice and carries it away, so no river is in flood under its ice, and it has to freeze again afterwards. The sea needs a harder cold.
- **Plants:** each kind blooms and bears fruit in its own months. New leaves are bright in spring. Oaks, birches and larches turn yellow, orange or red in autumn and stand bare in winter. In the tropics, thorn trees and baobabs lose their leaves in the dry season instead. Mushrooms only come out in autumn. Pointing at a plant tells whether it is in bloom, in fruit or without leaves.
- **Ground:** each biome has its own colors when it grows, in a drought, in the cold and when the leaves turn. Grass turns green with warmth and rain, so a steppe stays pale, a savanna goes from gold to green, and a rain forest never changes.
- **Light:** the days are long in summer and short in winter, and more so toward the poles. Nights are only a little darker for now, and are not drawn when the time runs faster than 60 times.

The names of the seasons follow the climate too:

| Climate | Seasons |
| --- | --- |
| Temperate | winter, spring, summer, autumn |
| Cold | the same, but winter lasts as long as it freezes and summer starts at 11 degrees |
| Tundra | long winter, thaw, short summer, autumn |
| Dry summer | wet winter, spring, dry summer, first rains |
| Subtropical monsoon | cool dry season, hot dry season, monsoon |
| Tropical | rainy season and dry season, or none where it rains all year |
| Hot desert | cool season and hot season |

Below the equator the seasons are the other way around. The length of the year and of the day, and the speeds of snow, ice and leaves, are first guesses to adjust by playing. So are the times of a step: those in snow follow [the measured effort](https://en.wikipedia.org/wiki/Pandolf_equation) of walking in it. Floods rise by less than a level, lakes keep their height, and neither cold nor storms hurt the player yet.

## Levels

Each plot has 400 levels of 2 m: 64 below its lowest ground and 335 above it. This holds the steepest square kilometers of the Himalayas, which climb by 600 m. Level 0 is close to the lowest ground of the first plot, and the world moves up and down with the player, so that a walk can lead from a beach to a summit. `DEEP` and `PEAK` in `src/world.rs` set these limits. A plot takes about 2.5 s of one processor core to make.

Every cell of every level holds air, solid rock, a floor or a ramp, so a cave can lie under walkable ground. Ramps are the only way to change level. They have the color of the ground, grass or earth, and only their light tells them apart: bright where they face north or west, dark where they face south or east.

The map is seen from above at a slight tilt. Outdoors the whole landscape shows, hills included, and high ground turns transparent where it hides the player. Under a roof the ground is cut at the player's level, so that the cave is visible.

`R` and `F` cut the ground at a chosen level. Solid ground there appears as a dark cut that hides what is above it. Lower levels stay visible through open air and look dimmer with depth. While the ground is cut, the list on the right lights the viewed level and puts a dot next to the player's. The debug panel gives the height above the sea.

## Run

Install Rust through rustup. In this directory run `cargo run --release --locked`. The toolchain file selects Rust 1.85.1. On macOS, install the Xcode command line tools for the linker.

On Apple Silicon, run `bash build-mac.command` to create the app and reveal it in Finder. The archive is saved as `dist/Swarm-macOS-arm64.zip`. The **Swarm native** workflow produces a **Swarm-macOS-arm64.zip** artifact. Extract the ZIP to get Swarm.app. The app is ad hoc signed for local testing and has no Apple notarization.

## Controls

### Choosing a place

A bar fills while the planet is made, and another one while the ground at the chosen start is made. Both follow the real work (`src/progress.rs`), so a new step of the generator should be counted there.

The planet is one map. Scroll to go closer, down to a few kilometers, and drag to move. A good place is already marked, so Enter starts at once. Click anywhere on land to start there instead. From far away, a good place is looked for around the click, up to about 120 km from it. From close by, the game starts at the pin itself, unless it stands in water. The finer maps are drawn in the background, and the map stays usable in the meantime.

| Input | Action |
| --- | --- |
| Scroll, or + / − | Zoom around the mouse |
| Drag, or WASD / ZQSD | Move the map |
| Click / double click | Put the pin down / go closer |
| Enter, or **Start here** | Start at the pin |
| R | Show a random place where one can live |
| V, or the list at the top right | Show another map: biomes, heights, Köppen climates, temperature, wind on a day in July and in January, rain in July and in January, drainage, sea currents, rock, and plates |
| N / T | Create another planet / open the real Earth. While a game waits, only the buttons do this, because it ends that game |
| Esc | Cancel, whole planet, back to the game, or the menu |

### In the game

Only the season, the temperature, the weather and a compass stay on the screen. The name of what the mouse points at shows when the mouse rests, and the name of a biome when the player enters it.

| Input | Action |
| --- | --- |
| WASD, which is ZQSD on an AZERTY keyboard | Tap for one step or hold to walk, toward the sides of the screen. Combine two keys for diagonals. Walk up a ramp to climb. |
| Shift | Hold to run |
| Q / E, which is A / E on an AZERTY keyboard | Turn the camera by an eighth to the left / to the right. The tiles are seen from their sides and, as diamonds, from their corners, one after the other. Everything keeps its size on the way. The red tip of the compass, at the top right, points to the north |
| Left click | Walk to a tile along the quickest path, on any level. A key takes over after the current step. |
| R / F | Cut the view one level up / down. Walking or Space returns to the player's view. |
| Right drag | Pan |
| Scroll or + / − | Zoom |
| 0 / Space | Restore initial zoom / follow the player |
| H | Show the controls, and change them |
| Esc | Close what is open, or open the menu: resume, controls, choose another place, quit. The time stands still, and games are not saved yet |
| Tab | Show or hide the map of the ground around the player. `V` goes from the ground to the biomes and to the heights |
| P | Show the planet, to start somewhere else. This starts over there. Esc returns to the game. |
| T | Make the time pass faster, then at its normal pace again |
| I | Show or hide the debug panel |
| G | Show or hide the grid |

### Changing the keys

`H`, or **Controls** in the menu, lists the keys. Click on one, then press the key that it should have. An action whose key is taken gets the old one in exchange, or none if something else needs that one. Esc, Enter, the mouse, `+`, `-` and `0` stay as they are. The choices are kept in `Swarm/keys.txt`, in `~/Library/Application Support` on a Mac and in `~/.config` on Linux.

On a Mac and on Windows, the keys go by their place, so that WASD is ZQSD on an AZERTY keyboard. The names on the screen follow the keyboard: the game guesses it from the language of the computer, then checks it with the first letters that are typed. On Linux the keys go by their letter, so an AZERTY keyboard needs its own choice.

### Debugging

`I` opens the debug panel, in the game and on the planet. In the game it lists the frame rate, the seed, the address of the start, the position, the height, the climate, the date, the wind, the rain, the snow, the river, and all about the tile under the mouse. On the planet it gives everything about the pin.

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

After a change to the generator, also run `cargo test --locked many_maps -- --ignored`, which checks the suggested start on 20 more planets.

All first-party targets, including tests, inherit the lint rules in Cargo.toml. Warnings, unsafe code, Clippy all, pedantic, nursery, unchecked integer arithmetic, unchecked indexing, panic-prone shortcuts, unfinished code and debugging macros are denied. Keep changes formatted and test new simulation behavior with deterministic seeds. Document any necessary exception at the narrowest scope with a reason. Do not disable lint groups.

The native executable accepts `--smoke-test` to open a window, render one frame and quit. This needs a graphical session. macOS uses Metal. CI detects device availability before testing the Mac window and explicitly reports a missing GPU. A separate Linux job exercises rendering through Mesa and Xvfb on every run.
