use color_eyre::eyre::Context;
use eframe::egui;
use eframe::wgpu::wgc::command::PassErrorScope;
use egui::{Ui, Vec2};
use egui_plot::{Line, Plot, PlotPoints};
//use tokio::sync::mpsc;

use crate::abstract_player::*;
use crate::config::*;
use crate::ui::UiMessage;
use crate::{STATIC_CONFIG, utils::*};
use std::collections::VecDeque;
use std::slice::Iter;
use std::time::{Duration, Instant};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
//use tokio::sync::broadcast;
//use tokio::sync::oneshot::Receiver;
use std::sync::mpsc::{Sender, Receiver};

/*
#[derive(Debug, Clone)]
pub enum UiMessage {
    UpdateConnectedPlayers((Id, String)),
}
*/

pub struct ServerGui {
    system: System,
    last_poll: Instant,
    tick: f64,
    cpu_history: VecDeque<(Percentage, f64)>,
    //cpu_now: Percentage,
    ram_history: VecDeque<(Percentage, f64)>,
    ram_total: GiB,
    players: Vec<(Id, String)>,
    //channel: (Sender<UiMessage>, Receiver<UiMessage>), //server_name: String,
    receiver: Receiver<UiMessage>,
                                                                             //server_desc: String
}

//impl std::default::Default for ServerGui {
impl ServerGui {
    const MAX_SAMPLES: usize = 64;
    const POLLING_INTERVAL: Duration = Duration::from_millis(500);
    const REPAINT_INTERVAL: Duration = Duration::from_millis(17); // Approx 60hz

    //pub fn init(server_name: &str, server_desc: &str, tx: broadcast::Sender<FromUiMessage>, rx: broadcast::Receiver<ToUiMessage>) -> Self {
    pub fn init(rx: Receiver<UiMessage>) -> Self {
        /*
        let mut sys = System::new_all().expect("Failed to initialize System");
        sys.refresh_cpu_usage();
        sys.refresh_cpu_frequency();
        sys.refresh_memory();
         */

        let mut sys = System::new_with_specifics(
            RefreshKind::nothing()
                //.with_cpu(CpuRefreshKind::nothing().with_frequency().with_usage())
                .with_cpu(CpuRefreshKind::nothing().with_usage())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        )
        .expect("Failed to initialize System");

        sys.refresh_cpu_usage();
        //sys.refresh_cpu_frequency();
        sys.refresh_memory();

        let total_ram = sys.total_memory() as f64 / B_TO_GB;
        let used_ram = sys.used_memory() as f64 / B_TO_GB;
        let cpu_now = sys.global_cpu_usage() as f64;
        //println!("Total ram {:?}", total_ram);

        let mut ram_history = VecDeque::with_capacity(Self::MAX_SAMPLES);
        let mut cpu_history = VecDeque::with_capacity(Self::MAX_SAMPLES);

        ram_history.push_back((Percentage(used_ram), 0f64));
        cpu_history.push_back((Percentage(cpu_now), 0f64));

        Self {
            system: sys,
            last_poll: Instant::now(),
            tick: 0.0,
            players: Vec::new(),
            //channel: (tx, rx),
            receiver: rx,
            //server_name: server_name.to_string(),
            //server_desc: server_desc.to_string(),
            cpu_history,
            //cpu_now: Percentage(cpu_now),
            ram_history,
            ram_total: GiB(total_ram),
        }
    }

    ///Samples the current system load if the `Duration` defined in `ServerGui::POLLING_INTERVAL` has passed.
    fn try_sample(&mut self) {
        if !(self.last_poll.elapsed() >= Self::POLLING_INTERVAL) {
            return;
        } 
        
        //Updating connected players
        if let Ok(update) = self.receiver.try_recv() {
            match update {
                UiMessage::UpdateConnectedPlayers(new_list) => self.players = new_list,
                _ => {}
            }
        }

        //self.system.refresh_cpu_frequency();
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.last_poll = Instant::now();

        let ram_used = self.ram_usage_as_percent();
        //println!("RAM {:?}", ram_used);

        let cpu_used = self.cpu_usage_as_percent();
        //let cpu_used =

        if self.cpu_history.len() >= Self::MAX_SAMPLES {
            self.cpu_history.pop_front();
        }

        if self.ram_history.len() >= Self::MAX_SAMPLES {
            self.ram_history.pop_front();
        }

        self.tick += Self::POLLING_INTERVAL.as_secs_f64();
        self.last_poll = Instant::now();

        self.cpu_history.push_back((cpu_used, self.tick));
        //self.cpu_now = cpu_used;

        self.ram_history.push_back((ram_used, self.tick));
    }

    fn fmt_player_list(&self) -> impl Iterator<Item = String> {
        self.players.iter().map(|(id, nm)| format!("{:9}: {}", id.0, nm))
    }
    
    #[inline]
    fn ram_usage_as_percent(&mut self) -> Percentage {
        let used = self.system.used_memory() as f64 / B_TO_GB;
        let percent = if self.ram_total > 0.0 {
            let a = Percentage(used / self.ram_total * 100.0);
            //println!("AAAA: {:?}", a);
            a
        } else {
            Percentage(0.0)
        };
        percent
    }

    #[inline]
    fn cpu_usage_as_percent(&mut self) -> Percentage {
        Percentage(self.system.global_cpu_usage() as f64)
    }

    #[inline]
    fn cpu_now(&self) -> f64 {
        //self.cpu_now.0;
        self.cpu_history[self.cpu_history.len() - 1].0.0
    }

    fn cpu_freq_now_ghz(&mut self) -> f64 {
        self.system.refresh_cpu_frequency();
        let mut freqs = Vec::with_capacity(16);
        for cpu in self.system.cpus() {
            let f = cpu.frequency();
            println!("{:?}", f);
            freqs.push(f);
        }
        let sum: u64 = freqs.iter().sum();
        sum as f64 / freqs.len() as f64 / 1000.0
        //self.system.cpus()
    }

    #[inline]
    fn ram_used_gib(&self) -> GiB {
        let pct = self.ram_history[self.ram_history.len() - 1].0.0;
        //println!("{pct}");
        let as_decimal = pct / 100.0;
        self.ram_total * as_decimal
    }

    pub fn load_icon() -> egui::IconData {
        let icon = include_bytes!("../../assets/logo.ico");
        let image = image::load_from_memory(icon)
            .wrap_err("Failed to load ServerGui icon from memory")
            .unwrap()
            .into_rgba8();

        let (width, height) = image.dimensions();

        egui::IconData {
            rgba: image.into_raw(),
            width,
            height,
        }
    }
}

impl eframe::App for ServerGui {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.try_sample();

        ui.request_repaint_after(Self::REPAINT_INTERVAL);

        egui::CentralPanel::default().show(ui, |ui| {
            let available_size = ui.available_size();
            let spacing = ui.spacing().item_spacing;

            let total_width = available_size.x - spacing.x;
            let left_width = total_width / 3.0;
            let right_width = total_width * (2.0 / 3.0);
            //
            
            ui.horizontal(|ui| {
                // left side with sysinfo and players
                ui.allocate_ui(Vec2::new(left_width, available_size.y), |ui| {
                    ui.vertical(|ui| {
                        ui.heading("System metrics");
                        //ui.add_space(4.0);
                        ui.separator();
                        
                        let half_height = (available_size.y - spacing.y) / 2.0;
                        let plot_heigt = (half_height - spacing.y) / 2.0;
                        let inner_width = left_width - spacing.y;
        
                        //ui.label(format!("CPU Frequency: {:.1} GHz", self.cpu_freq_now_ghz()));
                        ui.label(format!("CPU Usage: {:.1}%", self.cpu_now()));
                        Plot::new("cpu_plot")
                            .height(plot_heigt)
                            .include_y(0.0)
                            .include_y(100.0)
                            .allow_drag(false)
                            .allow_zoom(false)
                            .allow_scroll(false)
                            .allow_boxed_zoom(false)
                            .allow_axis_zoom_drag(false)
                            .show_x(false)
                            .show_crosshair(false)
                            .show(ui, |plot_ui| {
                                let points = PlotPoints::new(
                                    self.cpu_history
                                        .iter()
                                        .map(|pp| Percentage::to_plot_points(pp))
                                        .collect(),
                                );
                                plot_ui.line(Line::new("CPU %", points));
                            });
                        
                        ui.add_space(5.0);
        
                        ui.label(format!(
                            "RAM Usage: {:.2} / {:.2} GiB",
                            self.ram_used_gib().to_f64(),
                            self.ram_total.to_f64()
                        ));
                        Plot::new("ram_plot")
                            .height(plot_heigt)
                            .include_y(0.0)
                            .include_y(100.0)
                            .allow_drag(false)
                            .allow_zoom(false)
                            .allow_scroll(false)
                            .allow_boxed_zoom(false)
                            .allow_axis_zoom_drag(false)
                            .show_x(false)
                            .show_crosshair(false)
                            .show(ui, |plot_ui| {
                                let points = PlotPoints::new(
                                    self.ram_history
                                        .iter()
                                        .map(|pp| Percentage::to_plot_points(pp))
                                        .collect(),
                                );
                                plot_ui.line(Line::new("RAM %", points));
                                //plot_ui.set_plot_bounds_x(0..=inner_width);
                            });
                        
                        ui.allocate_ui(Vec2::new(inner_width, half_height), |ui| {
                            ui.heading("Players");
                            ui.separator();
                            ui.label(format!("Total: {}", self.players.len()));
                            
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                for pp in self.fmt_player_list() {
                                    ui.label(pp);
                                }
                            });
                        });
                    });
                });
                
                const PROMPT_HEIGHT: f32 = 6.0;
                
                // right side command prompt
                ui.allocate_ui(Vec2::new(right_width, available_size.y), |ui| {
                    let command_prompt_height = available_size.y - PROMPT_HEIGHT;
                    let terminal_height = available_size.y - command_prompt_height - spacing.y;
                    
                    ui.horizontal(|ui| {
                        ui.monospace("> ");
                    });
                });
            });

            //ui.add_space(10.0); // TODO adjust if necessary

            //ui.heading(STATIC_CONFIG.server_name.as_str());

            //ui.separator();
        });
    }
}
