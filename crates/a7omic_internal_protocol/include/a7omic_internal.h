#ifndef A7OMIC_INTERNAL_H
#define A7OMIC_INTERNAL_H

#include <stdint.h>

#ifdef _WIN32
#define A7OMIC_CALL __stdcall
#else
#define A7OMIC_CALL
#endif

#define A7OMIC_INTERNAL_ABI_VERSION 1u
#define A7OMIC_INTERNAL_OK 0u
#define A7OMIC_INTERNAL_BAD_ABI 1u
#define A7OMIC_INTERNAL_BUSY 2u
#define A7OMIC_INTERNAL_STALE_SESSION 3u
#define A7OMIC_INTERNAL_FAILED 4u
#define A7OMIC_INTERNAL_STOPPED 0u
#define A7OMIC_INTERNAL_RUNNING 1u
#define A7OMIC_INTERNAL_FAULTED 2u

typedef struct a7omic_start_reply {
    uint32_t code;
    uint32_t reserved;
    uint64_t session;
} a7omic_start_reply;

typedef struct a7omic_runtime_status {
    uint32_t abi_version;
    uint32_t size;
    uint32_t process_id;
    uint32_t state;
    uint64_t session;
    uint32_t game_features_available;
    uint32_t error;
} a7omic_runtime_status;

#ifdef __cplusplus
extern "C" {
#endif

uint32_t A7OMIC_CALL a7omic_internal_abi(void);
a7omic_start_reply A7OMIC_CALL a7omic_internal_start(uint32_t abi_version);
a7omic_runtime_status A7OMIC_CALL a7omic_internal_status(void);
uint32_t A7OMIC_CALL a7omic_internal_stop(uint64_t session);

#ifdef __cplusplus
}
#endif

#endif
