// comprobar <libmpv.so.2> <archivo o dirección> <resultado> [opción=valor...]
// Reproduce sin ventana ni sonido y compara el resultado: «h264+aac» (códecs, sin errores y hasta el final) o «error:-13» (código de
// mpv con el que debe fallar: -13 no se pudo abrir, -17 se abrió pero no es un vídeo). Termina con 0 si coincide.
#include <dlfcn.h>
#include <locale.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

#include <mpv/client.h>

#define F(nombre) __typeof__(&nombre) p_##nombre = (__typeof__(&nombre))dlsym(so, #nombre)

int main(int argc, char **argv) {
    if (argc < 4) {
        fprintf(stderr, "uso: comprobar <libmpv.so.2> <origen> <resultado> [opción=valor...]\n");
        return 2;
    }
    setlocale(LC_NUMERIC, "C");
    void *so = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    if (!so) {
        printf("MAL: %s\n", dlerror());
        return 1;
    }
    F(mpv_create);
    F(mpv_set_option_string);
    F(mpv_initialize);
    F(mpv_request_log_messages);
    F(mpv_command);
    F(mpv_wait_event);
    F(mpv_get_property_string);
    F(mpv_free);
    F(mpv_terminate_destroy);

    mpv_handle *m = p_mpv_create();
    if (!m) return 1;
    const char *fijas[][2] = {{"config", "no"}, {"vo", "null"}, {"ao", "null"}, {"untimed", "yes"}, {"network-timeout", "15"}};
    for (size_t i = 0; i < sizeof fijas / sizeof *fijas; i++) p_mpv_set_option_string(m, fijas[i][0], fijas[i][1]);
    for (int i = 4; i < argc; i++) {
        char *igual = strchr(argv[i], '=');
        if (!igual) return 2;
        *igual = 0;
        if (p_mpv_set_option_string(m, argv[i], igual + 1) < 0) {
            printf("MAL: mpv no acepta la opción %s\n", argv[i]);
            return 1;
        }
    }
    if (p_mpv_initialize(m) < 0) return 1;
    p_mpv_request_log_messages(m, "error");
    const char *orden[] = {"loadfile", argv[2], NULL};
    p_mpv_command(m, orden);

    char obtenido[256] = "sin respuesta en 40 s", errores[2048] = "";
    int con_errores = 0;
    for (time_t fin = time(NULL) + 40; time(NULL) < fin;) {
        mpv_event *e = p_mpv_wait_event(m, 1);
        if (e->event_id == MPV_EVENT_LOG_MESSAGE) {
            mpv_event_log_message *l = e->data;
            con_errores = 1;
            size_t n = strlen(errores);
            snprintf(errores + n, sizeof errores - n, "    [%s] %s", l->prefix, l->text);
        } else if (e->event_id == MPV_EVENT_PLAYBACK_RESTART) {
            // Estas propiedades solo existen con la imagen y el sonido ya decodificados.
            char *v = p_mpv_get_property_string(m, "video-params/pixelformat");
            char *a = p_mpv_get_property_string(m, "audio-params/format");
            char *vc = p_mpv_get_property_string(m, "current-tracks/video/codec");
            char *ac = p_mpv_get_property_string(m, "current-tracks/audio/codec");
            snprintf(obtenido, sizeof obtenido, "%s+%s", v && vc ? vc : "nada", a && ac ? ac : "nada");
            p_mpv_free(v), p_mpv_free(a), p_mpv_free(vc), p_mpv_free(ac);
        } else if (e->event_id == MPV_EVENT_END_FILE) {
            mpv_event_end_file *f = e->data;
            if (f->reason == MPV_END_FILE_REASON_ERROR) {
                snprintf(obtenido, sizeof obtenido, "error:%d", f->error);
            } else if (f->reason != MPV_END_FILE_REASON_EOF) {
                snprintf(obtenido, sizeof obtenido, "terminó por el motivo %d", f->reason);
            } else if (con_errores) {
                strcat(obtenido, " con errores");
            }
            break;
        }
    }
    p_mpv_terminate_destroy(m);
    int bien = !strcmp(obtenido, argv[3]);
    printf("%s: %s -> %s\n", bien ? "bien" : "MAL", argv[2], obtenido);
    if (!bien) printf("    se esperaba %s\n%s", argv[3], errores);
    return !bien;
}
