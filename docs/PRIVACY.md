# What Boreas asks, and whom

Boreas asks while its window is open: when it opens, every ten minutes after that, when the place or the units change, and with F5. The
clouds of the map are asked for only while the map is open. With the notification switched on it also asks at night, every 20 minutes for
the lights when the sky is clear, and once an hour for the clouds; never by day.

Answers are kept for ten minutes in `~/.cache/yggdrasil/weather`, together with the top bar's, and those of the map until
the next hour begins. After six hours they are deleted. No service needs an account or a key.

| Service | What for | What it learns |
| --- | --- | --- |
| [Open-Meteo](https://open-meteo.com/) (also its ensemble service) | temperatures, sky, ten days, clouds | your IP address, and your place rounded to two decimals (about a kilometer); for the clouds also a point 100 km from it. For the map: 176 points around its middle, which is rounded to a whole degree |
| [aviationweather.gov](https://aviationweather.gov/) (US government) | the temperature measured at the nearest airport | your IP address, and a box of about 130 km around your place |
| [NOAA SWPC](https://www.swpc.noaa.gov/) (US government) | Kp, the map of the lights, the solar wind | your IP address; the files are the same for everybody |

Boreas does not look for your place itself. It uses the one from Yggdrasil's Settings, under Weather: your time zone's main city, a place
you chose, or one from your IP address if you switched that on there.
