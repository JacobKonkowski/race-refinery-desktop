---
# Channels that are read in RaceRefinery. [Link to documentation](https://sajax.github.io/irsdkdocs/)

### Environment:
* AirDensity `float` (radian)
* AirPressure `float` (Pa)
* AirTemp `float` (Celsius)
* Alt `float` (metre)
* FogLevel `float` (percentage)
* Precipitation `float` (percentage)
* Skies `int`
  * 0 = clear
  * 1 = partly cloudy
  * 2 = mostly cloudy
  * 3 = overcast
* SolarAltitude `float` (radian)
* SolarAzimuth `float` (radian)
* TrackTempCrew `int` (Celsius)
* TrackWetness `enum`
  * irsdk_TrackWetness_UNKNOWN = 0
  * irsdk_TracKWetness_Dry = 1
  * irsdk_TracKWetness_MostlyDry = 2
  * irsdk_TracKWetness_VeryLightlyWet = 3
  * irsdk_TracKWetness_LightlyWet = 4
  * irsdk_TracKWetness_ModeratelyWet = 5
  * irsdk_TracKWetness_VeryWet = 6
  * irsdk_TracKWetness_ExtremelyWet = 7
* WeatherDeclaredWet `boolean`
* WindDir `float` (radian)
* WindVel `float` (m/s)

### Driver inputs:
* Brake `float`
* BrakeRaw `float`
* Clutch `float`
* HandBrake `float`
* HandBrakeRaw `float`
* PushToPass `boolean`
* SteeringWheelAngle `float` (radian)
* Throttle `float`
* ThrottleRaw `float`

### Electronics:
* BrakeABSactive `boolean`
* BrakeABSCutPct `float`
* EnergyBatteryToMGU_KLap `int`
* EnergyERSBattery `int` (joules)
* EnergyERSBatteryPct `float`
* EnergyMGU_KLapDeployPct `float`
* EngineWarnings `bitfield`
  * irsdk_waterTempWarning = 0x0001
  * irsdk_fuelPressureWarning = 0x0002
  * irsdk_oilPressureWarning = 0x0004
  * irsdk_engineStalled = 0x0008
  * irsdk_pitSpeedLimiter = 0x0010
  * irsdk_revLimiterActive = 0x0010
  * irsdk_oilTempWarning = 0x0010

### Pit information:
* FastRepairAvailable `int`
* FastRepairUsed `int`
* LeftTireSetsAvailable `int`
* LeftTireSetsUsed `int`
* P2P_Count `float`
* PitsOpen `boolean`
* PitstopActive `boolean`
* PitSvFlags `float`
  * irsdk_LFTireChange = 0x0001
  * irsdk_RFTireChange = 0x0002
  * irsdk_LRTireChange = 0x0004
  * irsdk_RRTireChange = 0x0008
  * irsdk_FuelFill = 0x0010
  * irsdk_WindshieldTearoff = 0x0010
  * irsdk_FastRepair = 0x0010
* PitSvFuel `float` (litre, kWH)
* PitSvLFP `float` (kP)
* PitSvLRP `float` (kP)
* PitSvRFP `float` (kP)
* PitSvRRP `float` (kP)
* PitSvTireCompound `int`
* RearTireSetsAvailable `int`
* RearTireSetsUsed `int`
* TireSetsAvailable `int`
* TireSetsUsed `int`

### Vehicle information:
* FuelLevel `float` (litre, kWh)
* FuelLevelPct `float`
* FuelPress `float`
* FuelUsePerHour `float` (kg/h)
* Gear `int`
* Lap `int`
* LapBestLap `float` (second)
* LapBestLapTime `int`
* OilLevel `float`
* OilPress `float`
* OilTemp `float`
* OnPitRoad `boolean`
* P2P_Status `boolean`
* PlayerTireCompound `int`
* RPM `float` (rev/min)
* Speed `float` (m/s)
* LFspeed `float`
* LFpressure `float`
* LFcoldPressure `float`
* LFtempL `float`
* LFtempM `float`
* LFtempR `float`
* LFwearL `float`
* LFwearM `float`
* LFwearR `float`
* LRspeed `float`
* LRpressure `float`
* LRcoldPressure `float`
* LRtempL `float`
* LRtempM `float`
* LRtempR `float`
* LRwearL `float`
* LRwearM `float`
* LRwearR `float`
* RFspeed `float`
* RFpressure `float`
* RFcoldPressure `float`
* RFtempL `float`
* RFtempM `float`
* RFtempR `float`
* RFwearL `float`
* RFwearM `float`
* RFwearR `float`
* RRspeed `float`
* RRpressure `float`
* RRcoldPressure `float`
* RRtempL `float`
* RRtempM `float`
* RRtempR `float`
* RRwearL `float`
* RRwearM `float`
* RRwearR `float`
* TireLF_RumblePitch `int`
* TireLR_RumblePitch `int`
* TireRF_RumblePitch `int`
* TireRR_RumblePitch `int`
* VelocityX `float`
* VelocityY `float`
* VelocityZ `float`
* VertAccel `float`
* Voltage `float`
* WaterLevel `float`
* WaterTemp `float`
* Yaw `float` (radian)
* YawNorth `float` (radian)
* YawRate `float`

### Vehicle position:
* CarLeftRight `enum`
  * irsdk_LROff
  * irsdk_LRClear
  * irsdk_LRCarLeft
  * irsdk_LRCarRight
  * irsdk_LRCarLeftRight
  * irsdk_LR2CarsLeft
  * irsdk_LR2CarsRight
* LatAccel `float`
* LongAccel `float`
* Pitch  `float` (radian)
* PitchRate `float`
* PlayerCarClassPosition `int`
* PlayerCarIdx `int`
* PlayerCarInPitStall `boolean` 
* PlayerCarPosition `int`
* PlayerTrackSurface `int`
* PlayerTrackSurfaceMaterial `int`
* Roll `float` (radian)
* RollRate `float`

### Session information from static YAML:
#### DriverInfo
* DriverCarSLShiftRPM
* DriverCarSLLastRPM
* DriverCarFuelMaxLtr
* DriverSetupPassedTech
* DriverCarIdx
* DriverCarSLBlinkRPM
* DriverCarRedLine
* DriverSetupName
* DriverIncidentCount
* Drivers `array`
  * CarClassID
  * CarClassShortName
  * CarIdx
  * CarNumber
  * CarScreenName
  * DivisionName
  * IRating
  * LicLevel
  * TeamID
  * TeamIncidentCount
  * TeamName
  * UserName
#### QualifyResultsInfo
* CarIdx
* ClassPosition
* FastestLap
* Position
#### SessionInfo
* Sessions `array`
  * ResultsFastestLap
  * ResultsOfficial
  * SessionName
  * SessionSubType
  * SessionTrackRubberState
  * SessionType
  * ResultsPositions `array`
    * CarIdx
    * ClassPosition
    * FastestLap
    * Incidents
    * Position
    * ReasonOutStr
#### WeekendInfo
* EventType
* HeatRacing
* NumCarClasses
* NumCarTypes
* Official
* QualifierMustStartRace
* TeamRacing
* TrackAirPressure
* TrackAirTemp
* TrackAltitude
* TrackCleanup
* TrackDisplayName
* TrackDynamicTrack
* TrackFogLevel
* TrackLength
* TrackNumTurns
* TrackPitSpeedLimit
* TrackPrecipitation
* TrackRelativeHumidity
* TrackSkies
* TrackSurfaceTemp
* TrackWeatherType
* TrackWindDir
* TrackWindVel
* TelemetryOptions
* WeekendOptions
  * EarthRotationSpeedupFactor
  * FastRepairsLimit
  * HardcoreLevel
  * IncidentLimit
  * IsFixedSetup
  * NightMode
  * NumStarts
  * RelativeHumidity
  * StandingStart
  * TimeOfDay
  * WeatherTemp
  * WeatherType
  * WindDirection
  * WindSpeed

### Misc:
* DisplayUnits `int`
  * 0 = English (psi, mph, inches)
  * 1 = Metric (kPA, kph, mm)
* SessionFlags `bitfield`
  * irsdk_checkered = 0x00000001
  * irsdk_white = 0x00000002
  * irsdk_green = 0x00000004
  * irsdk_yellow = 0x00000008
  * irsdk_red = 0x00000010
  * irsdk_blue = 0x00000020
  * irsdk_debris = 0x00000040
  * irsdk_crossed = 0x00000080
  * irsdk_yellowWaving = 0x00000100
  * irsdk_oneLapToGreen = 0x00000200
  * irsdk_greenHeld = 0x00000400
  * irsdk_tenToGo = 0x00000800
  * irsdk_fiveToGo = 0x00001000
  * irsdk_randomWaving = 0x00002000
  * irsdk_caution = 0x00004000
  * irsdk_cautionWaving = 0x00008000
  * irsdk_black = 0x00010000
  * irsdk_disqualify = 0x00020000
  * irsdk_servicible = 0x00040000
  * irsdk_furled = 0x00080000
  * irsdk_repair = 0x00100000
  * irsdk_startHidden = 0x10000000
  * irsdk_startReady = 0x20000000
  * irsdk_startSet = 0x40000000
  * irsdk_startGo = 0x80000000
* SessionLapsRemainEx `int`
* SessionLapsTotal `int`
* SessionState `bitfield`
  * irsdk_StateInvalid = 0x00000001
  * irsdk_StateGetInCar = 0x00000002
  * irsdk_StateWarmup = 0x00000004
  * irsdk_StateParadeLaps = 0x00000008
  * irsdk_StateRacing = 0x00000010
  * irsdk_StateCheckered = 0x00000010
  * irsdk_StateCoolDown = 0x00000010
* SessionTimeRemain `int`
* SessionTimeTotal `double`
* SteeringWheelAngleMax `float` (radian)