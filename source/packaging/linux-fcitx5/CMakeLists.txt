cmake_minimum_required(VERSION 3.16)
project(fcitx5-vietime LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Fcitx5Core REQUIRED)

set(VIETIME_FFI_LIB "${CMAKE_CURRENT_SOURCE_DIR}/libvietime_ffi.a" CACHE FILEPATH "Path to Rust libvietime_ffi.a")
set(VIETIME_FFI_INC "${CMAKE_CURRENT_SOURCE_DIR}" CACHE PATH "Path to vietime_ffi.h")

add_library(vietime MODULE fcitx5_vietime.cpp)
target_include_directories(vietime PRIVATE "${VIETIME_FFI_INC}")
target_link_libraries(vietime PRIVATE Fcitx5::Core "${VIETIME_FFI_LIB}" pthread dl)
set_target_properties(vietime PROPERTIES PREFIX "")

install(TARGETS vietime DESTINATION "${FCITX_INSTALL_ADDONDIR}")
install(FILES vietime-addon.conf DESTINATION "${FCITX_INSTALL_PKGDATADIR}/addon" RENAME vietime.conf)
install(FILES vietime.conf DESTINATION "${FCITX_INSTALL_PKGDATADIR}/inputmethod")
