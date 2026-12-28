/* reads one word a line, prints samples and FNV-32 of the voice that init/synth.c makes. Copyright (c) 2026 haruka_apps, MIT */
#define SYNTH_HOST_TEST 1
#define main synth_main
#include "synth.c"
#undef main
int main(void){ char b[256]; synth_speak_hello(1); printf("%u %08x\n",pcm_len,fnv1a_32((const u8*)pcm_buf,(usize)pcm_len*2)); while(fgets(b,sizeof b,stdin)){ b[strcspn(b,"\n")]=0; synth_speak_romaji(1,b); printf("%u %08x\n",pcm_len,fnv1a_32((const u8*)pcm_buf,(usize)pcm_len*2)); } return 0; }
