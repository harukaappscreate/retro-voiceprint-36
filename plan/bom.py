"""The parts list.  python3 bom.py  ->  ../data/bom.csv      The places and numbers come from hardware/tools/design.py; stock and prices are what the shops showed on the day that is written there."""
import csv, os, sys, collections
H=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,H+'/../hardware/tools'); import design as d
K='https://www.digikey.com/en/products/detail/'
# maker's number: what it is, maker, stock, price, shop and day, link, note
B={'ESP32-S3-WROOM-1-N16R8':('the brain','Espressif','3,112','6.76 USD','DigiKey 2026-12-27',K+'espressif-systems/ESP32-S3-WROOM-1-N16R8/16162642','16 MB flash, 8 MB PSRAM inside. No radio is used'),
'W25Q128JVSIQ':('birth memory, 16 MB','Winbond','120,182','5.50 EUR','DigiKey 2026-12-27','https://www.digikey.nl/en/products/detail/winbond-electronics/W25Q128JVSIQ/5803943',''),
'XF2M-4015-1A':('connector of the display','Omron','7,305','2.92 USD','Mouser 2026-12-27','https://www.lcsc.com/product-detail/C225713.html','40 ways, contacts on both sides'),
'IS31FL3731-QFLS2-TR':('driver of the 144 lamps','Lumissil','6,534','271 JPY','DigiKey 2026-12-28',K+'lumissil-microsystems/IS31FL3731-QFLS2-TR/4286442',''),
'150060AS75000':('lamp, amber 605 nm, 0603','Wuerth Elektronik','33,159','0.124 USD at 100','DigiKey 2026-12-27',K+'w%C3%BCrth-elektronik/150060AS75000/10468254','white line on the board = cathode'),
'430182050816':('key switch, 5.0 mm high','Wuerth Elektronik','14,510','0.444 USD at 100','Mouser 2026-12-27','https://www.digikey.com.au/en/products/detail/w%C3%BCrth-elektronik/430182050816/5209018','not turned by 90 degrees: contacts 1 and 3 are joined inside'),
'TCA9555PWR':('key reader','Texas Instruments','31,429','1.88 GBP','DigiKey 2026-12-27','https://www.digikey.co.uk/en/products/detail/texas-instruments/TCA9555PWR/2094665',''),
'68610614422':('connector of the flat cable, 6 ways, 1 mm, contacts below','Wuerth Elektronik','3,487','1.35 CAD','DigiKey 2026-12-27','https://www.digikey.ca/en/products/detail/w%C3%BCrth-elektronik/68610614422/2060490',''),
'MAX98357AETE+T':('amplifier','Analog Devices','38,419','4.08 USD','DigiKey, page of 2026-10-25',K+'analog-devices-inc-maxim-integrated/MAX98357AETE-T/4936122',''),
'AH1912-W-7':('lid sensor','Diodes Incorporated','2,450','0.43 USD','DigiKey 2026-12-28',K+'diodes-incorporated/AH1912-W-7/10071170',''),
'USB4120-03-C':('upright USB-C socket','GCT','152,176','0.89 USD','DigiKey 2026-12-28',K+'gct/USB4120-03-C/13547390','its legs are 0.95 mm long and end inside the 1.6 mm board: please fill the four slots with solder'),
'USBLC6-2SC6':('protection of the USB lines','STMicroelectronics','53,239','0.61 USD','DigiKey 2026-12-27','https://www.digikey.com/product-detail/en/USBLC6-2SC6/497-5235-1-ND/1121688',''),
'MF-MSMF110/16X-2':('fuse that comes back, 1.1 A','Bourns','1,317','0.64 USD','DigiKey 2026-12-27',K+'bourns-inc/MF-MSMF110-16X-2/26779931',''),
'SMF5.0A':('protection against more than 5 V','any maker','70,685','0.12 USD','LCSC 2026-12-27','https://www.lcsc.com/product-detail/C151296.html','white line on the board = cathode'),
'AP2112K-3.3TRG1':('3.3 V, 600 mA','Diodes Incorporated','164,780','0.22 GBP','DigiKey 2026-12-27','https://www.digikey.co.uk/en/products/detail/diodes-incorporated/AP2112K-3.3TRG1/AP2112K-3.3TRG1DICT-ND/4505257',''),
'AO3400A':('switch for the light of the display','Alpha & Omega Semiconductor','537,480','0.043 USD','LCSC 2026-12-26','https://www.lcsc.com/product-detail/C20917.html',''),
'PTV09A-4015F-B103':('volume, 10k, shaft 15 mm','Bourns','996','150 JPY','DigiKey 2026-12-28',K+'bourns-inc/PTV09A-4015F-B103/3781113','through the board'),
'TL3342F160QG':('BIRTH button','E-Switch','26,967','0.52 EUR','Mouser 2026-12-27','https://nl.mouser.com/en/ProductDetail/E-Switch/TL3342F160QG?qs=6C6BR4UgC3N80rVVEktZJA%3D%3D',''),
'CC0805KRX5R6BB106':('10 uF, 0805, X5R','YAGEO','536,088','0.54 USD','DigiKey 2026-12-27',K+'yageo/CC0805KRX5R6BB106/5884181',''),
'CL10B105KA8NNNC':('1 uF, 0603, X7R','Samsung Electro-Mechanics','2,978,030','0.008 USD','LCSC 2026-12-27','https://www.lcsc.com/product-detail/C29936.html',''),
'C0603C104K4RACTU':('0.1 uF, 0603, X7R','KEMET','7,477,213','0.13 USD','DigiKey 2026-12-27','https://digikey.com/product-detail/en/C0603C104K4RACTU/399-1096-1-ND/411371',''),
'RC0603FR-07330RL':('330 ohm, 0603','YAGEO','1,127,846','0.10 USD','DigiKey 2026-12-27',K+'yageo/RC0603FR-07330RL/727162',''),
'RC0603FR-074K7L':('4.7k, 0603','YAGEO','1,695,191','0.10 USD','DigiKey 2026-12-27',K+'yageo/RC0603FR-074K7L/727212',''),
'RC0603FR-075K1L':('5.1k, 0603','YAGEO','1,104,801','0.10 USD','DigiKey 2026-12-27',K+'yageo/RC0603FR-075K1L/727268',''),
'RC0603FR-0710KL':('10k, 0603','YAGEO','429,881','0.10 USD','DigiKey 2026-12-27','https://digikey.com/product-detail/en/RC0603FR-0710KL/311-10.0KHRDKR-ND/732774',''),
'RC0603FR-0747KL':('47k, 0603, sets the current of the lamps','YAGEO','not looked at','','','','')}
# put in by hand
HAND=[('DS1','NHD-2.8-240320AF-CSXP-F','display, 2.8 inch, 240 x 320, ST7789VI','Newhaven Display',1,'298','28.70 USD','DigiKey 2026-12-28',K+'newhaven-display-intl/NHD-2.8-240320AF-CSXP-F/9849907','taped behind FRONT, its film goes into J2'),
('W1','0152670203','flat cable, 6 ways, 1 mm, 51 mm, contacts on the SAME side at both ends','Molex',1,'48,366','3.84 CAD','DigiKey 2026-12-27','https://www.digikey.ca/en/products/detail/molex/0152670203/4427084','between J1 and J3, not twisted'),
('LS1','CMS-28528N-L152','loudspeaker, 28 mm, 8 ohm, 2 W, with wires','Same Sky',1,'3,955','5.04 USD','DigiKey 2026-12-28',K+'cui-devices/CMS-28528N-L152/6137734','glued behind the 61 holes'),
('J5 J6','pin header 1 x 14, 2.54 mm','joins FRONT and VOICE. Black bar 2.54 mm high','any',1,'','','','',''),('J7 J8','8 thin wires, 90 mm','joins BACK and FRONT','any',1,'','','','','twist the two USB wires a little'),
('MAG1-3','magnet 5 x 2 mm, neodymium','two close the lid, one works the lid sensor','any',3,'','','','','on the white circles of the lid'),('KNOB','knob for a 6 mm shaft','volume','any',1,'','','','',''),
('SCREWS','M3 screws, nuts, spacers','see docs/BUILD.md','any',1,'','','','','')]
if __name__=='__main__':
    g=collections.OrderedDict(); [g.setdefault(p['mpn'],[]).append(p) for p in d.PARTS if not p['nobom']]; assert set(g)==set(B),set(g)^set(B)
    with open(H+'/../data/bom.csv','w',newline='') as f:
        w=csv.writer(f); w.writerow(['ref','qty','part number','what','maker','package','board','soldered by','stock seen','price seen','seen at','link','note'])
        for m,L in g.items(): t,mk,st,pr,sh,ln,nt=B[m]; w.writerow([' '.join(p['ref'] for p in L),len(L),m,t,mk,L[0]['fp'].split(':')[1],' '.join(sorted({p['block'] for p in L})),'factory',st,pr,sh,ln,nt])
        for r,m,t,mk,n,st,pr,sh,ln,nt in HAND: w.writerow([r,n,m,t,mk,'','','hand',st,pr,sh,ln,nt])
    print(len(g),'kinds,',sum(map(len,g.values())),'parts by the factory;',len(HAND),'things by hand')
