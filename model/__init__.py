from model import audio
from model.amps import marshall_plexi_super_lead_1959
from model.pedals import (boss_bd2_blues_driver, boss_ce5_chorus, boss_dd3_delay,
                          boss_distortion_ds1, boss_ns2_noise_suppressor,
                          boss_rv6_reverb, boss_tr2_tremolo, dallas_fuzz_face,
                          dunlop_cry_baby_gcb95, ehx_big_muff, ibanez_ts808,
                          klon_centaur, mxr_dyna_comp, mxr_phase90, proco_rat)
from database import banco


# Ordem padrão da cadeia de sinal, como num pedalboard de verdade:
# wah -> compressor -> fuzz -> drives -> distorções -> noise gate ->
# modulação -> delay -> reverb.
CATALOGO = (
    dunlop_cry_baby_gcb95.DunlopCryBabyGCB95,
    mxr_dyna_comp.MXRDynaComp,
    dallas_fuzz_face.DallasFuzzFace,
    ehx_big_muff.EHXBigMuff,
    klon_centaur.KlonCentaur,
    ibanez_ts808.IbanezTS808,
    boss_bd2_blues_driver.BossBD2BluesDriver,
    boss_distortion_ds1.BossDistortionDS1,
    proco_rat.ProCoRAT,
    boss_ns2_noise_suppressor.NS2NoiseSuppressor,
    mxr_phase90.MXRPhase90,
    boss_ce5_chorus.BossCE5Chorus,
    boss_tr2_tremolo.BossTR2Tremolo,
    boss_dd3_delay.BossDD3Delay,
    boss_rv6_reverb.BossRV6Reverb,
)


class Init:
    audio = audio.Audio()
    sr = audio.get_sample_rate()
    banco = banco.Banco()
    for _cls in CATALOGO:
        audio.add_pedal(_cls(sr))
    audio.add_amp(marshall_plexi_super_lead_1959.MarshallPlexiSuperLead1959(sr))
    del _cls
