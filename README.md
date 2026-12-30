<h1 align="center"><img src="boreas.svg" width="96" alt=""><br>Boreas</h1>

<p align="center">Weather and the northern lights: can I see them tonight, and why not?</p>

<p align="center">
  <a href="#try-it">Try it</a> ·
  <a href="docs/HOW_IT_WORKS.md">How it works</a> ·
  <a href="docs/PRIVACY.md">What it asks, and whom</a>
</p>

<p align="center"><a href="LICENSE"><img src="https://img.shields.io/badge/license-MPL--2.0-blue.svg" alt="License"></a></p>

![The Aurora page: the sky toward the north with the lights in it, and why they could be seen](docs/screenshots/aurora.png)

Boreas is the weather app of [Yggdrasil](https://github.com/Artifex-Technologies/Yggdrasil), the desktop of
[Labyrinth OS](https://github.com/Artifex-Technologies/Labyrinth_OS). It shows the same numbers as the weather in the top bar, with more room
for them.

## What it shows

| | |
| --- | --- |
| **Can I see them tonight?** | One sentence, and its three reasons: is it dark, is the sky clear, are the lights near enough |
| **Where to look** | The sky toward the pole, with the lights as high as they would stand and the clouds before them |
| **The night, hour by hour** | How high the lights stand and how much of the sky is covered |
| **Kp and the solar wind** | Kp for the next days, the Kp that your place needs, and what the solar wind means right now |
| **The map** | The lights, the clouds, and the night over the land around you, now and for the next 24 hours |
| **The weather** | Now, the next 36 hours in the colors of the sky, and ten days |
| **A notification, if you want one** | Once a night at most, when it is dark, clear, and the lights are near enough. Off until you switch it on |
| **How sure it is** | Three models, and how far they are apart |

![The Weather page: now, the next 36 hours, and ten days](docs/screenshots/weather.png)

![The Map page: the lights over Canada, clouds moving in from the west, and the line up to which the lights can be seen](docs/screenshots/map.png)

<sub>The clouds in the first and the last picture are made up.</sub>

## What is coming

- Boreas in Agora, Labyrinth's app store.

## Try it

With stable Rust, on Linux with Wayland or X11:

```sh
cargo run --release -p boreas
```

The place and the units are the ones in Yggdrasil's Settings, under Weather. On another desktop the place is your time zone's main city.

Only the answer for tonight, for any latitude and longitude, in a terminal (with curl):

```sh
cargo run --example tonight -- 69.65 18.96
```

## Good to know

- **No account and no key.** Your place goes to the weather services rounded to about a kilometer. NOAA does not learn it.
  [Whom it asks](docs/PRIVACY.md)
- **It says "could".** Kp and NOAA's map are averages. A night can turn out better or worse.
- City lights, mountains, and trees are not taken into account.
- Everything works with the keyboard and a screen reader. F5 asks the services again.

## Notices

- Weather and clouds: [Open-Meteo.com](https://open-meteo.com/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), free for
  non-commercial use. Measured temperatures: [aviationweather.gov](https://aviationweather.gov/), public domain.
- Space weather: [NOAA Space Weather Prediction Center](https://www.swpc.noaa.gov/), public domain.
- The Earth's magnetic field: [IGRF-14](https://www.ncei.noaa.gov/products/international-geomagnetic-reference-field), International
  Association of Geomagnetism and Aeronomy.
- Coasts, lakes, and borders: made with [Natural Earth](https://www.naturalearthdata.com/), public domain.
