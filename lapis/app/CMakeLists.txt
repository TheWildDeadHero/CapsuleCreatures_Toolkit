cmake_minimum_required(VERSION 3.22)
project(Lapis VERSION 0.1.0 LANGUAGES CXX)

set(QT_MIN_VERSION 6.5.0)
set(KF_MIN_VERSION 6.0.0)
set(CXX_QT_CMAKE_VERSION 0.9.1)

find_package(ECM ${KF_MIN_VERSION} REQUIRED NO_MODULE)
list(APPEND CMAKE_MODULE_PATH ${ECM_MODULE_PATH})

include(KDEInstallDirs)
include(KDECMakeSettings)
include(KDECompilerSettings NO_POLICY_SCOPE)
include(FeatureSummary)
include(FetchContent)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Qt6 ${QT_MIN_VERSION} REQUIRED COMPONENTS Core DBus Gui Multimedia Widgets)
find_package(KF6 ${KF_MIN_VERSION} REQUIRED COMPONENTS ColorScheme Config ConfigWidgets CoreAddons I18n IconThemes WidgetsAddons XmlGui)

# Joins the Rust core to the interface: builds the bridge's crate with cargo and adds its generated headers.
FetchContent_Declare(CxxQt GIT_REPOSITORY https://github.com/KDAB/cxx-qt-cmake.git GIT_TAG ${CXX_QT_CMAKE_VERSION})
FetchContent_MakeAvailable(CxxQt)
cxx_qt_import_crate(MANIFEST_PATH ../Cargo.toml CRATES studio_bridge CRATE_TYPES staticlib
                    QT_MODULES Qt6::Core Qt6::Gui)

add_executable(projectlapis
   src/action_list.cpp
   src/ask_dialog.cpp
   src/canvas_widget.cpp
   src/cell_delegate.cpp
   src/code_edit.cpp
   src/desktop_colors.cpp
   src/flow_layout.cpp
   src/form_controls.cpp
   src/form_view.cpp
   src/looks.cpp
   src/main.cpp
   src/main_window.cpp
   src/native/desktop_actions.cpp
   src/native/native_view.cpp
   src/native/navigation.cpp
   src/native/place_view.cpp
   src/page_area.cpp
   src/performance.cpp
   src/python_view.cpp
   src/role_icons.cpp
   src/row_list.cpp
   src/section_box.cpp
   src/settings_dialog.cpp
   src/sound_player.cpp
   src/view_chooser.cpp
)
target_link_libraries(projectlapis PRIVATE
   studio_bridge
   Qt6::Core Qt6::DBus Qt6::Gui Qt6::Multimedia Qt6::Widgets
   KF6::ColorScheme KF6::ConfigCore KF6::ConfigWidgets KF6::CoreAddons KF6::I18n KF6::IconThemes KF6::WidgetsAddons
   KF6::XmlGui
)
target_include_directories(projectlapis PRIVATE src)
target_compile_definitions(projectlapis PRIVATE TRANSLATION_DOMAIN="projectlapis"
                           LAPIS_VERSION="${PROJECT_VERSION}")

install(TARGETS projectlapis ${KDE_INSTALL_TARGETS_DEFAULT_ARGS})
install(PROGRAMS org.capsulecreatures.lapis.desktop DESTINATION ${KDE_INSTALL_APPDIR})

feature_summary(WHAT ALL FATAL_ON_MISSING_REQUIRED_PACKAGES)
