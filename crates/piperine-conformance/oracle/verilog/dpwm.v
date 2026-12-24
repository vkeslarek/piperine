// The twin of the buck's `Dpwm` (`examples/buck/src/dpwm.msl`, its rules in `examples/buck/SPEC.md` sections 5, 8.2 and 8.3) at the fixed duty word 1325,
// on the 200 MHz clock of `Osc`: the dithered width over a frame of eight periods, the dead time, one period cut by `oc` and one by `sink_oc`.
// Kept from showing: every register has an initial value; the monitor `Never` has no twin (it records and drives nothing); the clock and the count change at
// every edge and are not printed, for the outputs at their instants say the same; the current limits change between rising edges, never with one.
`timescale 1ps/1ps
module dpwm(input wire clk, input wire run, input wire [11:0] duty, input wire oc, input wire sink_oc,
            output reg hs, output reg ls, output wire sample, output reg cut);
    localparam [8:0] PERIOD = 9'd400, DEAD = 9'd4;
    reg [8:0] count = 9'd0;
    reg [8:0] width = 9'd0;
    reg [2:0] frame = 3'd0;
    reg [8:0] hs_off = 9'd0;
    reg hs_cut = 1'b0;
    reg ls_cut = 1'b0;
    initial begin
        hs = 1'b0;
        ls = 1'b0;
        cut = 1'b0;
    end
    assign sample = count == 9'd0;

    wire wrap = count == PERIOD - 9'd1;
    wire [8:0] next = wrap ? 9'd0 : count + 9'd1;
    wire [2:0] coming = frame + 3'd1;
    wire [2:0] turned = {coming[0], coming[1], coming[2]};
    wire [8:0] dithered = duty[11:3] + (turned < duty[2:0] ? 9'd1 : 9'd0);
    wire [8:0] w = wrap ? dithered : width;
    wire hs_trip = !wrap && (hs_cut || (hs && oc));
    wire ls_trip = !wrap && (ls_cut || (ls && sink_oc));
    wire hs_next = run && !hs_trip && next < w;
    wire [8:0] off_at = wrap ? w : (hs && !hs_next) ? next : hs_off;
    wire ls_next = run && !hs_next && !ls_trip && next >= off_at + DEAD && next < PERIOD - DEAD;

    always @(posedge clk) begin
        count <= next;
        width <= w;
        hs_off <= off_at;
        hs_cut <= hs_trip;
        ls_cut <= ls_trip;
        hs <= hs_next;
        ls <= ls_next;
        if (wrap) begin
            frame <= coming;
            cut <= hs_cut;
        end
    end
endmodule

module testbench;
    reg clk = 1'b0;
    reg run = 1'b1;
    reg [11:0] duty = 12'd1325;
    reg oc = 1'b0;
    reg sink_oc = 1'b0;
    wire hs;
    wire ls;
    wire sample;
    wire cut;
    dpwm dut(.clk(clk), .run(run), .duty(duty), .oc(oc), .sink_oc(sink_oc), .hs(hs), .ls(ls), .sample(sample), .cut(cut));

    always #2500 clk = !clk;

    initial begin
        #4300000 oc = 1'b1;         // 4.3 us: in the pulse of the third period
        #20000 oc = 1'b0;
        #2880000 sink_oc = 1'b1;    // 7.2 us: on the low side of the fourth
        #20000 sink_oc = 1'b0;
        #12780000 $finish;          // 20 us: ten periods, more than a frame
    end

    always_comb $display("oc %0d %b", $time, oc);
    always_comb $display("sink_oc %0d %b", $time, sink_oc);
    always_comb $display("hs %0d %b", $time, hs);
    always_comb $display("ls %0d %b", $time, ls);
    always_comb $display("sample %0d %b", $time, sample);
    always_comb $display("cut %0d %b", $time, cut);
endmodule
