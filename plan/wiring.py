"""What is joined to what. The circuit drawing and the firmware both read the tables that this writes.
python3 wiring.py outdir  ->  connections.csv, pins.csv, keys.csv   (lamps.csv comes from hardware/tools/lamps_draw.py)"""
import csv, sys, os, collections
from geom import *
# the 14 pins between FRONT and VOICE, in the order of the print (left to right, seen from the front)
HEADER=['5V','3V3','GND','LCD_BL','I2C_SCL','I2C_SDA','LCD_SCK','LCD_MOSI','LCD_CS','GND','LCD_DC','LCD_RST','LAMP_EN','GND']
# the 8 wires between BACK and FRONT, left to right on the back wall seen from behind
CABLE=['5V','3V3','GND','USB_DP','USB_DM','GND','VOL','BIRTH_N']
FFC=['3V3','GND','I2C_SDA','I2C_SCL','KEY_INT_N','GND']
GPIO={'GPIO0':'BOOT_N','GPIO1':'LCD_RST','GPIO2':'LCD_DC','GPIO3':'LCD_CS','GPIO4':'MEM_CS_N','GPIO5':'MEM_CLK','GPIO6':'MEM_DI','GPIO7':'MEM_DO','GPIO8':'LID','GPIO9':'VOL','GPIO10':'BIRTH_N','GPIO12':'LAMP_EN','GPIO14':'AMP_EN','GPIO19':'USB_DM','GPIO20':'USB_DP','GPIO21':'I2S_DIN','GPIO38':'KEY_INT_N','GPIO39':'I2C_SCL','GPIO40':'I2C_SDA','GPIO41':'LCD_SCK','GPIO42':'LCD_MOSI','GPIO45':'LCD_BL','GPIO47':'I2S_BCLK','GPIO48':'I2S_LRCLK','GPIO43':'UART_TX','GPIO44':'UART_RX'}
USE={'BOOT_N': 'writing mode: hold to GND while USB is plugged in. Pull-up inside the chip', 'LCD_RST': 'display: reset', 'LCD_DC': 'display: command or data', 'LCD_CS': 'display: select. The chip reads this pin at the start, so no resistor outside', 'MEM_CS_N': 'birth memory: select. 10k to 3.3 V', 'MEM_CLK': 'birth memory: clock, 40 MHz', 'MEM_DI': 'birth memory: data to it', 'MEM_DO': 'birth memory: data from it', 'LID': 'lid sensor. Low = closed', 'VOL': 'volume knob, ADC1', 'BIRTH_N': 'BIRTH button, low = pressed. 10k to 3.3 V', 'LAMP_EN': 'lamp driver SDB. 10k to GND: dark while the chip starts', 'AMP_EN': 'amplifier SD_MODE. 10k to GND: silent while the chip starts', 'USB_DM': 'USB D-', 'USB_DP': 'USB D+', 'I2S_DIN': 'sound: data', 'KEY_INT_N': 'a key has changed, low. 10k to 3.3 V', 'I2C_SCL': 'I2C clock, 400 kHz. 4.7k to 3.3 V', 'I2C_SDA': 'I2C data. 4.7k to 3.3 V', 'LCD_SCK': 'display: clock, 40 MHz', 'LCD_MOSI': 'display: data', 'LCD_BL': 'light of the display, PWM above 20 kHz. 10k to GND: off while the chip starts', 'I2S_BCLK': 'sound: bit clock', 'I2S_LRCLK': 'sound: left or right', 'UART_TX': 'test pad only', 'UART_RX': 'test pad only'}
C=[]   # board, part, pin, net, note
def j(bd,part,**k):
    for p,n in k.items(): C.append((bd,part,p.lstrip('_'),n,''))
F,V,K,BKD='FRONT','VOICE','KEY','BACK'
for g_,n in GPIO.items(): C.append((F,'U1 ESP32-S3-WROOM-1-N16R8',g_,n,USE[n]))
j(F,'U1 ESP32-S3-WROOM-1-N16R8',**{'3V3':'3V3','GND':'GND','EN':'EN'}); j(F,'R1 10k',_1='EN',_2='3V3'); j(F,'C1 1uF',_1='EN',_2='GND'); j(F,'TP EN, GND',_1='EN',_2='GND'); j(F,'TP BOOT, GND',_1='BOOT_N',_2='GND'); j(F,'TP UART',_1='UART_TX',_2='UART_RX')
j(F,'U2 W25Q128JVSIQ',CS='MEM_CS_N',CLK='MEM_CLK',DI='MEM_DI',DO='MEM_DO',WP='MEM_WP_N',HOLD='MEM_HOLD_N',VCC='3V3',GND='GND')
for r,n in(('R2 10k','MEM_CS_N'),('R3 10k','MEM_WP_N'),('R4 10k','MEM_HOLD_N'),('R5 4.7k','I2C_SDA'),('R6 4.7k','I2C_SCL'),('R7 10k','KEY_INT_N'),('R8 10k','BIRTH_N')): j(F,r,_1=n,_2='3V3')
for r,n in(('R9 10k','LCD_BL'),('R10 10k','AMP_EN'),('R11 10k','LAMP_EN')): j(F,r,_1=n,_2='GND')
j(F,'U3 MAX98357AETE+T',VDD='5V',GND='GND',DIN='I2S_DIN',BCLK='I2S_BCLK',LRCLK='I2S_LRCLK',SD_MODE='AMP_EN',GAIN_SLOT='5V',OUTP='SPK_P',OUTN='SPK_N'); j(F,'LS1 CMS-28528N-L152',_1='SPK_P',_2='SPK_N')
j(F,'U4 AH1912-W-7',VDD='3V3',OUT='LID',GND='GND')
j(F,'C2 10uF, C3 0.1uF at U3',_1='5V',_2='GND'); j(F,'C4 10uF, C5 0.1uF at U1; C6 0.1uF at U2; C7 0.1uF at U4',_1='3V3',_2='GND')
for i,n in enumerate(FFC): C.append((F,'J1 Wurth 68610614422',str(i+1),n,'')); C.append((K,'J3 Wurth 68610614422',str(6-i),n,'')) # the cable is not twisted and both connectors touch it from below: way 1 of one is way 6 of the other
for i,n in enumerate(HEADER): C.append((F,'JH 1x14, 2.54 mm',str(i+1),n,'')); C.append((V,'JH 1x14, 2.54 mm',str(i+1),n,''))
for i,n in enumerate(CABLE): C.append((BKD,'JW 8 wires',str(i+1),n,'')); C.append((F,'JW 8 wires',str(i+1),n,''))
j(V,'J2 XF2M-4015-1A (NHD-2.8-240320AF-CSXP-F)',SCK='LCD_SCK',SDI='LCD_MOSI',CS='LCD_CS',DC='LCD_DC',RES='LCD_RST',VDD='3V3',GND='GND',LED_A='BL_A',LED_K='BL_K'); 
for r in('R20 330','R21 330','R22 330'): j(V,r,_1='5V',_2='BL_A')
j(V,'Q1 AO3400A',G='LCD_BL',D='BL_K',S='GND')
j(V,'U5 IS31FL3731-QFLS2-TR',VCC='3V3',GND='GND',SDA='I2C_SDA',SCL='I2C_SCL',SDB='LAMP_EN',AD='GND',R_EXT='LAMP_R',C_FILT='LAMP_C',CA1_9='LAMP_A1..A9',CB1_9='LAMP_B1..B9'); j(V,'R23 47k',_1='LAMP_R',_2='GND'); j(V,'C20 0.1uF',_1='LAMP_C',_2='GND'); j(V,'D1..D144 150060AS75000',AK='LAMP_A1..A9',KA='LAMP_B1..B9'); j(V,'C21 1uF, C22 0.1uF at U5',_1='3V3',_2='GND')
for u,a0,ks in(('U6 TCA9555PWR (0x20)','GND',0),('U7 TCA9555PWR (0x21)','3V3',16)): j(K,u,VCC='3V3',GND='GND',SDA='I2C_SDA',SCL='I2C_SCL',INT='KEY_INT_N',A0=a0,A1='GND',A2='GND'); j(K,'C 0.1uF at '+u[:2],_1='3V3',_2='GND')
j(BKD,'J4 USB4120-03-C',VBUS='VBUS',GND='GND',DP='USB_DP_J',DM='USB_DM_J',CC1='CC1',CC2='CC2'); j(BKD,'R30 5.1k',_1='CC1',_2='GND'); j(BKD,'R31 5.1k',_1='CC2',_2='GND'); j(BKD,'F1 MF-MSMF110/16X-2',_1='VBUS',_2='5V'); j(BKD,'D145 SMF5.0A',K='5V',A='GND')
j(BKD,'U9 USBLC6-2SC6',IO1_in='USB_DP_J',IO1_out='USB_DP',IO2_in='USB_DM_J',IO2_out='USB_DM',VBUS='5V',GND='GND'); j(BKD,'U8 AP2112K-3.3TRG1',VIN='5V',EN='5V',VOUT='3V3',GND='GND'); j(BKD,'C30 1uF',_1='5V',_2='GND'); j(BKD,'C31 10uF',_1='3V3',_2='GND')
j(BKD,'RV1 PTV09A-4015F-B103',_1='GND',_2='VOL',_3='3V3'); j(BKD,'SW35 TL3342F160QG (BIRTH)',_1='BIRTH_N',_2='GND')
# keys: 32 keys, 32 inputs. Left half of the board to U6, right half to U7, so that no line crosses the middle.
code=lambda c:{'<':'0x08','~':'0x0A','SPACE':'0x20','HELLO':'types "hello" + 0x0A'}.get(c) or hex(ord(c.lower()))
def key_table():
    ks=keys(); order=sorted(range(32),key=lambda i:(ks[i]['u'],-ks[i]['v'])); 
    half=[sorted(h,key=lambda i:(-ks[i]['v'],ks[i]['u'])) for h in(order[:16],order[16:])]; T_={}
    for c,h in enumerate(half):
        for n,i in enumerate(h): T_[i]=(0x20+c,n//8,n%8)
    return [(ks[i]['ch'].replace('<','BACKSPACE').replace('~','ENTER'),*T_[i],round(ks[i]['u'],2),ks[i]['v'],code(ks[i]['ch'])) for i in range(32)]
for n,a,p,b,u,v,_ in key_table():
    net=f'KEY_{n}'.replace(',','COMMA').replace('.','DOT'); C.append((K,'U6 TCA9555PWR (0x20)' if a==0x20 else 'U7 TCA9555PWR (0x21)',f'P{p}{b}',net,'')); sw=2 if n in('SPACE','HELLO') else 1
    for s in range(sw): C.append((K,f'SW {n}{"ab"[s] if sw>1 else ""} 430182050816','1',net,'')); C.append((K,f'SW {n}{"ab"[s] if sw>1 else ""} 430182050816','2','GND',''))
def check():
    bad=[]; gp=[c for c in C if c[1].startswith('U1') and c[2].startswith('GPIO')]; assert len({c[2] for c in gp})==len(gp)
    for g_ in('GPIO35','GPIO36','GPIO37'): assert g_ not in GPIO
    n=collections.defaultdict(set); [n[c[3]].add((c[0],c[1],c[2])) for c in C]; bad=[k for k,v in n.items() if len(v)<2 and k not in('UART_TX','UART_RX')]
    # a net that lives on two boards must be in the cable between them
    boards=collections.defaultdict(set); [boards[c[3]].add(c[0]) for c in C]
    for k,b in boards.items():
        if V in b and len(b)>1 and k not in HEADER: bad.append((k,'not in header'))
        if K in b and len(b)>1 and k not in FFC: bad.append((k,'not in flat cable'))
        if BKD in b and len(b)>1 and k not in CABLE: bad.append((k,'not in back cable'))
    kt=key_table(); assert len({t[1:4] for t in kt})==32
    return len(C),len(n),bad
if __name__=='__main__':
    o=sys.argv[1] if len(sys.argv)>1 else '../out/data'; os.makedirs(o,exist_ok=True)
    w=lambda f,h,r: csv.writer(open(f'{o}/{f}','w',newline='',encoding='utf-8')).writerows([h]+list(r))
    w('connections.csv',['board','part','pin','net','note'],C); w('pins.csv',['pin','net','use'],[(g_,n,USE[n]) for g_,n in GPIO.items()]); w('keys.csv',['key','tca9555','port','bit','u_mm','v_mm','sends'],[(t[0],hex(t[1]),*t[2:]) for t in key_table()])
    a,b,bad=check(); print('connections',a,'nets',b,'loose or missing',bad); assert not bad
